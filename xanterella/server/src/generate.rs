use std::{
    collections::BTreeMap,
    fmt::Write,
    fs,
    fs::create_dir_all,
    io::Error,
    path::{Path, PathBuf},
    sync::Arc,
};
use crate::creation::packages::PackagesResponse;
use xanterella_core::database::db::DBPackage;
use prolyxena::engine::generator::generate::IntoNixValue;

use axum::{Json, extract::State, http::StatusCode};
use prolyxena::engine::{formater::write::Write as WalkTree, generator::generate::Modify, lexer::vfs::FsData};
use serde_json::{Value, json};
use xanterella_core::{
    EventsFailed, Xanterella,
    database::db::{DBHost, DBModul, DBProfile, DBRaw, DBTemplate, GenerationStatus},
    git::GitManager,
    xanterella::{CommandRunner, EventFormat, EventState},
};

use crate::{
    ApiError, AppState, NixChecking,
    config::check_config,
    creation::{
        hosts::HostsResponse, modules::ModulesResponse, profiles::ProfilesResponse, templates::TemplatesResponse,
    },
};

pub trait FormatHosts {
    fn into_format(self) -> HostsResponse;
}

impl FormatHosts for DBHost {
    fn into_format(self) -> HostsResponse {
        HostsResponse::from(self)
    }
}

impl FormatHosts for HostsResponse {
    fn into_format(self) -> HostsResponse {
        self
    }
}

pub trait FormatProfiles {
    fn into_format(self) -> ProfilesResponse;
}

impl FormatProfiles for DBProfile {
    fn into_format(self) -> ProfilesResponse {
        ProfilesResponse::from(self)
    }
}

impl FormatProfiles for ProfilesResponse {
    fn into_format(self) -> ProfilesResponse {
        self
    }
}

pub trait FormatModules {
    fn into_format(self) -> ModulesResponse;
}

impl FormatModules for DBModul {
    fn into_format(self) -> ModulesResponse {
        ModulesResponse::from(self)
    }
}

impl FormatModules for ModulesResponse {
    fn into_format(self) -> ModulesResponse {
        self
    }
}

pub trait FormatTemplates {
    fn into_format(self) -> TemplatesResponse;
}

impl FormatTemplates for DBTemplate {
    fn into_format(self) -> TemplatesResponse {
        TemplatesResponse::from(self)
    }
}

impl FormatTemplates for TemplatesResponse {
    fn into_format(self) -> TemplatesResponse {
        self
    }
}

pub trait FormatPackages {
    fn into_format(self) -> PackagesResponse;
}

impl FormatPackages for DBPackage {
    fn into_format(self) -> PackagesResponse {
        PackagesResponse::from(self)
    }
}

impl FormatPackages for PackagesResponse {
    fn into_format(self) -> PackagesResponse {
        self
    }
}

pub async fn generate_config(State(state): State<Arc<AppState>>) -> Result<(StatusCode, Json<Value>), ApiError> {
    let lock = Arc::clone(&state.lock).try_lock_owned().map_err(|_| {
        eprintln!("Generation-Fehler: Run could be started due to another currently running");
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

    let templates = state.db.list_templates().await.map_err(|err| {
        eprintln!("Generation-Fehler: Templates konnten nicht aus der DB abgerufen werden: {}", err);
        ApiError::InternalError
    })?;

    let raw = state.db.list_raw().await.map_err(|err| {
        eprintln!("Generation-Fehler: Raw-Files konnten nicht aus der DB abgerufen werden: {}", err);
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
    if generate_hosts(&state.xanterella, &mut prolyxena, hosts).await.is_err() {
        eprintln!("Generation-Fehler: Could not generate all hosts");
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
    if generate_profiles(&mut prolyxena, profiles).await.is_err() {
        eprintln!("Generation-Fehler: Could not generate all profiles");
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
    if generate_modules(&mut prolyxena, modules).await.is_err() {
        eprintln!("Generation-Fehler: Could not generate all modules");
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
    if generate_templates(&mut prolyxena, templates).await.is_err() {
        eprintln!("Generation-Fehler: Could not generate all templates");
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
    if generate_raw(raw, staging.path()).await.is_err() {
        eprintln!("Generation-Fehler: Could not generate all raw-files");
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

pub async fn generate_hosts<H: FormatHosts, C: CommandRunner>(
    xanterella: &Xanterella<C>, prolyxena: &mut FsData, hosts: Vec<H>,
) -> Result<Vec<String>, ApiError> {
    let mut temp = String::with_capacity(64);
    let mut hosts_to_generate = Vec::new();
    let (hosts_template, colmena_template) = xanterella.get_templates().map_err(|err| {
        eprintln!("Generation-Error: Could not parse Templates: {:#?}", err);
        ApiError::InternalError
    })?;
    let mut hosts_string = hosts_template.start;
    let mut colmena_string = colmena_template.start;

    for i in hosts {
        let data = i.into_format();
        temp.clear();
        write!(&mut temp, "hosts/{}/configuration.nix", data.hostname).map_err(|err| {
            eprintln!("InternalError: Variable could not be written: {}", err);
            ApiError::InternalError
        })?;
        prolyxena.generate_file(&temp, data.config).map_err(|err| {
            eprintln!(
                "Generation-Fehler: 'configuration.nix' could not be created for host: '{}': {}",
                data.hostname, err
            );
            ApiError::InternalError
        })?;

        temp.clear();
        write!(&mut temp, "hosts/{}/hardware-configuration.nix", data.hostname).map_err(|err| {
            eprintln!("InternalError: Variable could not be written: {}", err);
            ApiError::InternalError
        })?;
        prolyxena.generate_file(&temp, data.hardware).map_err(|err| {
            eprintln!(
                "Generation-Fehler: 'hardware-configuration.nix' could not be created for host: '{}': {}",
                data.hostname, err
            );
            ApiError::InternalError
        })?;

        temp.clear();
        if data.remote_deploy {
            write!(&mut temp, "{} = {{ deployment = {{ targetHost = null; allowLocalDeployment = true; buildOnTarget = true; }}; imports = [ {} ]; }};", data.hostname, data.imports).map_err(|err| {
                eprintln!("InternalError: Variable could not be written: {}", err);
                ApiError::InternalError
            })?;
        } else {
            write!(&mut temp, "{} = {{ deployment = {{ targetHost = \"{}\"; targetUser = taruser; buildOnTarget = false; keys = commonSSHKeys; }}; imports = [ {} ]; }};", data.hostname, data.hostname, data.imports).map_err(|err| {
                eprintln!("InternalError: Variable could not be written: {}", err);
                ApiError::InternalError
            })?;
        }

        colmena_string.push_str(&temp);

        temp.clear();
        write!(&mut temp, "{} = withSystem \"{}\" ({{ pkgs-new, pkgs-unstable, pkgs-bleeding}}: inputs.nixpkgs.lib.nixosSystem {{ system = \"{}\"; specialArgs = {{ inputs = inputs; pkgs-new = pkgs-new; pkgs-unstable = pkgs-unstable; pkgs-bleeding = pkgs-bleeding; }}; modules = [ {} ]; }});", data.hostname, data.system, data.system, data.imports).map_err(|err| {
            eprintln!("InternalError: Variable could not be written: {}", err);
            ApiError::InternalError
        })?;
        hosts_string.push_str(&temp);

        hosts_to_generate.push(data.hostname);
    }

    colmena_string.push_str(&colmena_template.ending);
    hosts_string.push_str(&hosts_template.ending);

    prolyxena.generate_file("flake-modules/colmena-hosts.nix", colmena_string).map_err(|err| {
        eprintln!("Generation-Fehler: 'colmena-hosts.nix' could not be created: {}", err);
        ApiError::InternalError
    })?;

    prolyxena.generate_file("flake-modules/hosts.nix", hosts_string).map_err(|err| {
        eprintln!("Generation-Fehler: 'hosts.nix' could not be created: {}", err);
        ApiError::InternalError
    })?;

    Ok(hosts_to_generate)
}

pub async fn generate_profiles<P: FormatProfiles>(
    prolyxena: &mut FsData, profiles: Vec<P>,
) -> Result<Vec<String>, ApiError> {
    let mut temp = String::with_capacity(64);
    let mut profiles_to_generate = Vec::new();

    for i in profiles {
        let data = i.into_format();
        temp.clear();
        if &data.dir == "base" {
            write!(&mut temp, "profiles/{}.nix", data.name).map_err(|err| {
                eprintln!("InternalError: Variable could not be written: {}", err);
                ApiError::InternalError
            })?;
        } else {
            write!(&mut temp, "profiles/{}/{}.nix", data.dir, data.name).map_err(|err| {
                eprintln!("InternalError: Variable could not be written: {}", err);
                ApiError::InternalError
            })?;
        }

        prolyxena.generate_file(&temp, data.options).map_err(|err| {
            eprintln!("Generation-Fehler: Profile '{}' could not be created: {}", temp, err);
            ApiError::InternalError
        })?;

        profiles_to_generate.push(temp.clone());
    }

    Ok(profiles_to_generate)
}

pub async fn generate_modules<M: FormatModules>(
    prolyxena: &mut FsData, modules: Vec<M>,
) -> Result<Vec<String>, ApiError> {
    let mut generated_paths = Vec::with_capacity(modules.len());
    let mut imports_by_category: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for module in modules {
        let data = module.into_format();
        let path = if data.category.is_empty() {
            format!("modules/{}.nix", data.name)
        } else {
            format!("modules/{}/{}.nix", data.category, data.name)
        };
        prolyxena.generate_file(&path, data.config).map_err(|err| {
            eprintln!("Generation-Fehler: Modul '{}' konnte nicht erstellt werden: {}", path, err);
            ApiError::InternalError
        })?;
        generated_paths.push(path);

        let imports = imports_by_category.entry(data.category).or_default();
        if !data.name.contains("secrets") {
            imports.push(format!("./{}.nix", data.name));
        }
    }

    let mut root_imports = Vec::new();
    for (category, imports) in imports_by_category {
        if category.is_empty() {
            root_imports.extend(imports);
            continue;
        }

        let path = format!("modules/{}/default.nix", category);
        let content = format!("{{ imports = [ {} ]; }}", imports.join(" "));
        prolyxena.generate_file(&path, content).map_err(|err| {
            eprintln!("Generation-Fehler: '{}' konnte nicht erstellt werden: {}", path, err);
            ApiError::InternalError
        })?;
        root_imports.push(format!("./{}", category));
    }

    let content = format!("{{ imports = [ {} ]; }}", root_imports.join(" "));
    prolyxena.generate_file("modules/default.nix", content).map_err(|err| {
        eprintln!("Generation-Fehler: 'modules/default.nix' konnte nicht erstellt werden: {}", err);
        ApiError::InternalError
    })?;
    Ok(generated_paths)
}

pub async fn generate_templates<T: FormatTemplates>(
    prolyxena: &mut FsData, templates: Vec<T>,
) -> Result<Vec<String>, ApiError> {
    let mut templates_to_generate = Vec::new();

    for i in templates {
        let data = i.into_format();
        prolyxena.generate_file(&data.path, data.config).map_err(|err| {
            eprintln!("Generation-Fehler: Template '{}' could not be created: {}", data.name, err);
            ApiError::InternalError
        })?;
        templates_to_generate.push(data.name);
    }
    Ok(templates_to_generate)
}

pub async fn generate_raw<P: AsRef<Path>>(raw: Vec<DBRaw>, base_dir: P) -> Result<Vec<String>, ApiError> {
    let mut raws_to_generate = Vec::new();

    for i in raw {
        let path = raw_output_path(base_dir.as_ref(), Path::new(&i.path)).map_err(|err| {
            eprintln!("Generation-Fehler: Ungültiger Raw-Pfad '{}': {}", i.path, err);
            ApiError::InternalError
        })?;

        if let Some(parent) = path.parent()
            && let Err(err) = create_dir_all(parent)
        {
            eprintln!("Generation-Fehler: Could create Dir for Raw-File '{}': {}", i.path, err);
            return Err(ApiError::InternalError);
        }

        if let Err(err) = fs::write(&path, &i.content) {
            eprintln!("Generation-Fehler: Raw-File '{}' could not be created: {}", i.path, err);
            return Err(ApiError::InternalError);
        }
        raws_to_generate.push(i.path);
    }
    Ok(raws_to_generate)
}

fn raw_output_path(base: &Path, relative: &Path) -> std::io::Result<PathBuf> {
    use std::{io::ErrorKind, path::Component};

    let mut path = base.to_path_buf();
    for component in relative.components() {
        match component {
            Component::CurDir => continue,
            Component::Normal(name) if name != ".git" => path.push(name),
            _ => return Err(Error::new(ErrorKind::InvalidInput, "expected a relative project path")),
        }
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_symlink() => {
                return Err(Error::new(ErrorKind::InvalidInput, "symlink in raw path"));
            }
            Err(err) if err.kind() != ErrorKind::NotFound => return Err(err),
            _ => {}
        }
    }
    if path == base {
        return Err(Error::new(ErrorKind::InvalidInput, "missing file name"));
    }
    Ok(path)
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

#[cfg(test)]
mod module_generation_tests {
    use prolyxena::engine::{core::NixValue, generator::query::SearchContent};

    use super::*;

    fn assert_imports(tree: &mut FsData, file: &str, paths: &[&str]) {
        let NixValue::AttrSet(attrs) = tree.search_tree(file).unwrap() else {
            panic!("expected an attribute set in {file}");
        };
        let expected = paths.iter().map(|path| NixValue::Path(path.to_string())).collect();
        assert_eq!(attrs.get("imports"), Some(&NixValue::List(expected)), "{file}");
    }

    #[tokio::test]
    async fn keeps_module_imports_relative_to_each_default_file() {
        let entries = [
            ("desktop", "audio"),
            ("", "common"),
            ("base", "shell"),
            ("desktop", "editor"),
            ("desktop", "secrets"),
            ("server/mail", "smtp"),
        ];
        let modules = entries
            .into_iter()
            .map(|(category, name)| ModulesResponse {
                id: 0,
                hash: None,
                name: name.into(),
                desc: String::new(),
                category: category.into(),
                options: String::new(),
                config: "{}".into(),
            })
            .collect();
        let mut tree = FsData::new("");
        let paths = generate_modules(&mut tree, modules).await.unwrap();
        assert_eq!(
            paths,
            [
                "modules/desktop/audio.nix",
                "modules/common.nix",
                "modules/base/shell.nix",
                "modules/desktop/editor.nix",
                "modules/desktop/secrets.nix",
                "modules/server/mail/smtp.nix"
            ]
        );
        for path in paths {
            tree.search_tree(&path).unwrap();
        }
        assert_imports(&mut tree, "modules/default.nix", &["./common.nix", "./base", "./desktop", "./server/mail"]);
        assert_imports(&mut tree, "modules/base/default.nix", &["./shell.nix"]);
        assert_imports(&mut tree, "modules/desktop/default.nix", &["./audio.nix", "./editor.nix"]);
        assert_imports(&mut tree, "modules/server/mail/default.nix", &["./smtp.nix"]);
    }

    #[tokio::test]
    async fn empty_module_list_still_generates_root_default() {
        let mut tree = FsData::new("");
        assert!(generate_modules(&mut tree, Vec::<ModulesResponse>::new()).await.unwrap().is_empty());
        assert_imports(&mut tree, "modules/default.nix", &[]);
    }
}

#[cfg(test)]
mod generation_output_tests {
    use prolyxena::engine::generator::query::{Query, SearchContent};

    use super::*;

    #[tokio::test]
    async fn colmena_includes_both_deployment_modes() {
        let hosts = [("local", true), ("remote", false)].map(|(name, remote_deploy)| HostsResponse {
            id: 0,
            hash: None,
            hostname: name.into(),
            remote_deploy,
            ip: String::new(),
            system: "x86_64-linux".into(),
            profiles: String::new(),
            hardware: "{}".into(),
            options: String::new(),
            config: "{}".into(),
            imports: String::new(),
        });
        let mut tree = FsData::new("");
        {
            let templates = tempfile::tempdir().unwrap();
            let mut app = crate::test_helper::tests_utils::test_state().await.xanterella.clone();
            app.paths.template_dir = Some(templates.path().to_owned());
            generate_hosts(&app, &mut tree, Vec::from(hosts)).await
        }
        .unwrap();
        let colmena = tree.search_tree("flake-modules/colmena-hosts.nix").unwrap();
        for host in ["local", "remote"] {
            assert_eq!(colmena.query_exact_mut(&[host, "deployment", "targetHost"]).len(), 1, "{host}");
        }
    }

    #[test]
    fn raw_paths_stay_in_private_staging_tree() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path();
        assert_eq!(raw_output_path(base, Path::new("assets/icon.bin")).unwrap(), base.join("assets/icon.bin"));
        for invalid in ["", ".", "../other", "assets/../../other", "/absolute", ".git/config"] {
            assert!(raw_output_path(base, Path::new(invalid)).is_err(), "{invalid}");
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(base, base.join("link")).unwrap();
            assert!(raw_output_path(base, Path::new("link/file")).is_err());
            assert!(raw_output_path(base, Path::new("link")).is_err());
        }
    }
}
