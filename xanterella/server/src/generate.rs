use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use axum::{Json, extract::State, http::StatusCode};
use prolyxena::engine::{formater::write::Write as WalkTree, lexer::vfs::FsData};
use serde_json::{Value, json};
use xanterella_core::{
    EventsFailed,
    database::db::GenerationStatus,
    generate::{generate_hosts, generate_modules, generate_profiles, generate_raw, generate_templates},
    git::GitManager,
    xanterella::{EventFormat, EventState},
};

use crate::{ApiError, AppState, NixChecking, config::check_config};

pub async fn generate_config(State(state): State<Arc<AppState>>) -> Result<(StatusCode, Json<Value>), ApiError> {
    let lock = Arc::clone(&state.lock).try_lock_owned().map_err(|_| {
        eprintln!("Generation-Fehler: Run could not be started due to another currently running");

        ApiError::Conflict
    })?;

    let generation_id = state.db.add_generation().await.map_err(|err| {
        eprintln!("Database-Error: DB could not create a new run: {:#?}", err);

        ApiError::InternalError
    })?;

    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: "Generating Config".to_string(),
    });

    tokio::spawn(async move {
        let _lock = lock;

        let status = match run_generation(&state, generation_id).await {
            Ok(status) => status,
            Err(err) => {
                eprintln!("Generation {} failed: {:?}", generation_id, err);

                GenerationStatus::Failed
            }
        };

        if let Err(err) = state.db.update_generation_status(generation_id, &status).await {
            eprintln!("Status für Generation {} konnte nicht gespeichert werden: {}", generation_id, err);
        }

        eprintln!("Generation - Finished");

        let _ = state.tx.send(EventFormat {
            state: EventState::Finish,
            step: "Generated Config".to_string(),
        });
    });

    Ok((
        StatusCode::ACCEPTED,
        Json(json!({
            "status": "run started",
            "generation": generation_id,
        })),
    ))
}

pub async fn run_generation(state: &Arc<AppState>, id: i64) -> Result<GenerationStatus, ApiError> {
    let git_config = state.config.read().await.clone();

    let git = GitManager::new(
        git_config.repo_url.clone(),
        git_config.config_directory.clone(),
        git_config.repo_main_branch.clone(),
    );

    let git = git.await.init().await.map_err(|err| {
        eprintln!("Generation-Fehler: Git: {:#?}", err);

        ApiError::InternalError
    })?;

    let git = git.check().await.map_err(|err| {
        match err {
            EventsFailed::GitRevParseNotMatching => {
                eprintln!("Generation-Fehler: Root of Repo does not match declared root");
            }
            _ => {
                eprintln!("Generation-Fehler: Git: {:#?}", err);
            }
        };

        ApiError::InternalError
    })?;

    let git = git.fetch().await.map_err(|err| {
        eprintln!("Generation-Fehler: Git: {:#?}", err);

        ApiError::InternalError
    })?;

    let git = git.checkout(id).await.map_err(|err| {
        eprintln!("Generation-Fehler: Git: {:#?}", err);

        ApiError::InternalError
    })?;

    let hosts = state.db.list_hosts().await.map_err(|err| {
        eprintln!("Generation-Fehler: Hosts konnten nicht aus der DB abgerufen werden: {}", err);

        ApiError::InternalError
    })?;

    let profiles = state.db.list_profiles().await.map_err(|err| {
        eprintln!("Generation-Fehler: Profiles konnten nicht aus der DB abgerufen werden: {}", err);

        ApiError::InternalError
    })?;

    let modules = state.db.list_modules().await.map_err(|err| {
        eprintln!("Generation-Fehler: Module konnten nicht aus der DB abgerufen werden: {}", err);

        ApiError::InternalError
    })?;

    let mut templates = state.db.list_templates().await.map_err(|err| {
        eprintln!("Generation-Fehler: Templates konnten nicht aus der DB abgerufen werden: {}", err);

        ApiError::InternalError
    })?;

    let raw = state.db.list_raw().await.map_err(|err| {
        eprintln!("Generation-Fehler: Raw-Files konnten nicht aus der DB abgerufen werden: {}", err);

        ApiError::InternalError
    })?;

    let packages = state.db.list_packages().await.map_err(|err| {
        eprintln!("Generation-Fehler: Packages konnten nicht aus der DB abgerufen werden: {}", err);

        ApiError::InternalError
    })?;

    let staging = tempfile::tempdir().map_err(|err| {
        eprintln!("Generation-Fehler: Could not create tempory directory: {}", err);

        ApiError::InternalError
    })?;

    let mut prolyxena = FsData::new(&staging.path().display().to_string());

    prolyxena.set_sort(true);

    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: "Creating Hosts".to_string(),
    });

    if let Err(err) = generate_hosts(&state.xanterella, &mut prolyxena, hosts).await {
        eprintln!("Generation-Fehler: Could not generate all hosts: {err}");

        return Err(ApiError::InternalError);
    }

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: "Created Hosts".to_string(),
    });

    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: "Creating Profiles".to_string(),
    });

    if let Err(err) = generate_profiles(&mut prolyxena, profiles).await {
        eprintln!("Generation-Fehler: Could not generate all profiles: {err}");

        return Err(ApiError::InternalError);
    }

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: "Created Profiles".to_string(),
    });

    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: "Creating Modules".to_string(),
    });

    if let Err(err) = generate_modules(&mut prolyxena, modules).await {
        eprintln!("Generation-Fehler: Could not generate all modules: {err}");

        return Err(ApiError::InternalError);
    }

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: "Created Modules".to_string(),
    });

    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: "Creating Templates".to_string(),
    });

    if let Err(err) = generate_templates(&mut prolyxena, &mut templates, packages).await {
        eprintln!("Generation-Fehler: Could not generate all templates: {err}");

        return Err(ApiError::InternalError);
    }

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: "Created Templates".to_string(),
    });

    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: "Writing Files".to_string(),
    });

    if let Err(err) = prolyxena.walk_tree() {
        eprintln!("Generation-Fehler: Konnte die Configs nicht erstellen: {}", err);

        return Err(ApiError::InternalError);
    };

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: "Wrote Files".to_string(),
    });

    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: "Creating Raw-Files".to_string(),
    });

    if let Err(err) = generate_raw(raw, staging.path()).await {
        eprintln!("Generation-Fehler: Could not generate all raw-files: {err}");

        return Err(ApiError::InternalError);
    }

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: "Created Raw-Files".to_string(),
    });

    let git = git.check().await.map_err(|err| {
        eprintln!("Generation-Fehler: Git: {:#?}", err);

        ApiError::InternalError
    })?;

    clean_directory(&PathBuf::from(git_config.config_directory.clone())).await.map_err(|err| {
        eprintln!("Generation-Fehler: Konnte den Ordner nicht säubern: {}", err);

        ApiError::InternalError
    })?;

    let dst = PathBuf::from(&git_config.config_directory);

    tokio::task::spawn_blocking(move || copy_closure(staging.path(), dst))
        .await
        .map_err(|err| {
            eprintln!("Generation-Error: Multithreading-Error: {}", err);

            ApiError::InternalError
        })?
        .map_err(|err| {
            eprintln!("Generation-Error: IO-Error: {:#?}", err);

            ApiError::InternalError
        })?;

    let git = git.add().await.map_err(|err| {
        eprintln!("Generation-Fehler: Git: {:#?}", err);

        ApiError::InternalError
    })?;

    let Some(git) = git.diff_check().await.map_err(|err| {
        eprintln!("Generation-Fehler: Git: {:#?}", err);

        ApiError::InternalError
    })?
    else {
        return Ok(GenerationStatus::Unchanged);
    };

    let to_check_or_not_to_check = {
        let mut settings = state.settings.write().await;

        match settings.nixchecking {
            NixChecking::True => {
                let _ = state.tx.send(EventFormat {
                    state: EventState::Action,
                    step: "Checking Nix Flake".to_string(),
                });

                true
            }
            NixChecking::False => {
                let _ = state.tx.send(EventFormat {
                    state: EventState::Action,
                    step: "Not checking Nix Flake".to_string(),
                });

                false
            }
            NixChecking::PauseFor(time) => {
                settings.nixchecking = if time > 1 {
                    let _ = state.tx.send(EventFormat {
                        state: EventState::Action,
                        step: format!("Not checking Nix Flake for {} times", time - 1),
                    });

                    NixChecking::PauseFor(time - 1)
                } else {
                    let _ = state.tx.send(EventFormat {
                        state: EventState::Action,
                        step: "Not checking Nix Flake".to_string(),
                    });

                    NixChecking::True
                };

                false
            }
        }
    };

    if to_check_or_not_to_check && check_config(State(state.clone())).await.is_err() {
        eprintln!("Generation-Fehler: Config ist fehlerhaft");

        git.reset().await.map_err(|err| {
            eprintln!("Generation-Error: Could restore previose Git-Index: {:#?}", err);

            ApiError::InternalError
        })?;

        return Err(ApiError::InternalError);
    };

    let git = git.commit("Xanterella: Changes").await.map_err(|err| {
        eprintln!("Generation-Fehler: Git: {:#?}", err);

        ApiError::InternalError
    })?;

    let git = git.push().await.map_err(|err| {
        eprintln!("Generation-Fehler: Git: {:#?}", err);

        ApiError::InternalError
    })?;

    let token = fs::read_to_string(&git_config.git_token_path).map_err(|err| {
        eprintln!("Generation-Error: GitHub-Token could not be extracted: {}", err);

        ApiError::InternalError
    })?;

    let _git = git.pull_request(&git_config.git_provider, id, token.trim()).await.map_err(|err| {
        eprintln!("Generation-Error: GitHub: {:#?}", err);

        ApiError::InternalError
    })?;

    Ok(GenerationStatus::Finished)
}

pub async fn clean_directory(dir: &Path) -> Result<(), std::io::Error> {
    if !dir.exists() {
        return Ok(());
    }

    for entry in fs::read_dir(dir)? {
        let entry = entry?;

        let path = entry.path();

        if path.file_name().and_then(|n| n.to_str()) == Some(".git") {
            continue;
        }

        if path.is_dir() {
            fs::remove_dir_all(&path)?;
        } else {
            fs::remove_file(&path)?;
        }
    }

    Ok(())
}

pub fn copy_closure(checkout_dir: impl AsRef<Path>, main_dir: impl AsRef<Path>) -> std::io::Result<()> {
    let src = checkout_dir.as_ref();

    let dst = main_dir.as_ref();

    std::fs::create_dir_all(dst)?;

    for entry in std::fs::read_dir(src)? {
        let entry = entry?;

        let kind = entry.file_type()?;

        let target = dst.join(entry.file_name());

        if entry.file_name() == ".git" {
            return Err(std::io::Error::other("Generation-Error: Staging contains .git-Entry"));
        }

        if kind.is_dir() {
            copy_closure(entry.path(), &target)?;
        } else if kind.is_file() {
            std::fs::copy(entry.path(), target)?;
        } else {
            return Err(std::io::Error::other("Generation-Error: Unexpected filetype in staging"));
        }
    }

    Ok(())
}
