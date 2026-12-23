use std::{convert::Infallible, fs::remove_dir_all, sync::Arc};
use crate::creation::packages::delete_package;
use crate::creation::packages::check_package;
use crate::creation::packages::create_package;
use crate::creation::packages::list_packages;
use crate::creation::packages::compare_package_hash;
use crate::creation::packages::update_package;
use crate::creation::templates::get_template_source;
use crate::creation::templates::put_template_source;
use crate::creation::hosts::get_host_source;
use crate::creation::packages::put_package_source;
use crate::creation::packages::get_package_source;
use crate::creation::modules::put_modul_source;
use crate::creation::modules::get_modul_source;
use crate::creation::profiles::put_profile_source;
use crate::creation::profiles::get_profile_source;
use crate::creation::hosts::put_host_source;

use axum::{
    Json, Router,
    extract::{Path, State},
    response::{
        Html, IntoResponse, Sse,
        sse::{Event, KeepAlive},
    },
    routing::{get, post},
};
use prolyxena::engine::lexer::vfs::*;
use serde_json::{Value, json};
use tokio_stream::{Stream, StreamExt, wrappers::BroadcastStream};
use xanterella_core::{
    XanterellaInstall,
    prolyxena::Nixtractor,
    xanterella::{EventFormat, EventState},
};

use crate::{
    ApiError, AppState,
    config::check_config,
    creation::{
        generation::{check_generation, create_generation, list_generations, update_generation},
        hosts::{
            check_host, compare_host_hash, create_host, delete_host, host_add_option, host_add_profile,
            host_remove_option, host_remove_profile, list_hosts, update_host,
        },
        modules::{check_modul, compare_modul_hash, create_modul, delete_modul, list_modules, update_modul},
        profiles::{
            check_profile, compare_profile_hash, create_profile, delete_profile, list_profiles, profile_add_option,
            profile_remove_option, update_profile,
        },
        raw::{check_raw, compare_raw_hash, create_raw, delete_raw, list_raw, update_raw},
        templates::{
            check_template, compare_template_hash, create_template, delete_template, list_templates, update_template,
        },
    },
    deploy::{deploy_all, deploy_selected},
    generate::generate_config,
    settings::{change_setting, get_setting},
};

pub fn create_app(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/", get(dashboard))
        .route("/health", get(health_check))
        .route("/stream", get(event_stream))
        .route("/extract", get(extract_configs))
        .route("/clear", get(clear))
        .route("/hosts", get(list_hosts))
        .route("/hosts/create", post(create_host))
        .route("/hosts/update", post(update_host))
        .route("/hosts/hash", post(compare_host_hash))
        .route("/hosts/:hostname", get(check_host).delete(delete_host))
        .route("/hosts/:hostname/profiles", post(host_add_profile).delete(host_remove_profile))
        .route("/hosts/:hostname/option", post(host_add_option).delete(host_remove_option))
        .route("/hosts/:hostname/source/:field", get(get_host_source).put(put_host_source))
        .route("/profiles", get(list_profiles))
        .route("/profiles/create", post(create_profile))
        .route("/profiles/update", post(update_profile))
        .route("/profiles/hash", post(compare_profile_hash))
        .route("/profiles/:name", get(check_profile).delete(delete_profile))
        .route("/profiles/:name/option", post(profile_add_option).delete(profile_remove_option))
        .route("/profiles/:name/source/options", get(get_profile_source).put(put_profile_source))
        .route("/modules", get(list_modules))
        .route("/modules/create", post(create_modul))
        .route("/modules/update", post(update_modul))
        .route("/modules/hash", post(compare_modul_hash))
        .route("/modules/:name", get(check_modul).delete(delete_modul))
        .route("/modules/:name/source/:field", get(get_modul_source).put(put_modul_source))
        .route("/templates", get(list_templates))
        .route("/templates/create", post(create_template))
        .route("/templates/update", post(update_template))
        .route("/templates/hash", post(compare_template_hash))
        .route("/templates/:name", get(check_template).delete(delete_template))
        .route("/templates/:name/source", get(get_template_source).put(put_template_source))
        .route("/raw", get(list_raw))
        .route("/raw/create", post(create_raw))
        .route("/raw/update", post(update_raw))
        .route("/raw/hash", post(compare_raw_hash))
        .route("/raw/:name", get(check_raw).delete(delete_raw))
        .route("/packages", get(list_packages))
        .route("/packages/create", post(create_package))
        .route("/packages/update", post(update_package))
        .route("/packages/hash", post(compare_package_hash))
        .route("/packages/:name", get(check_package).delete(delete_package))
        .route("/packages/:name/source", get(get_package_source).put(put_package_source))
        .route("/generations", get(create_generation).post(update_generation))
        .route("/generations/:id", get(check_generation))
        .route("/generations/list", get(list_generations))
        .route("/deploy", get(deploy_all).post(deploy_selected))
        .route("/config/check", get(check_config))
        .route("/settings", get(get_setting).post(change_setting))
        .route("/generate", get(generate_config))
        .route("/wipe", get(wipe_config))
        .with_state(state)
}

pub async fn dashboard() -> Html<&'static str> {
    Html(include_str!("../website/index.html"))
}

pub async fn event_stream(State(state): State<Arc<AppState>>) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let rx = state.tx.subscribe();
    let stream = BroadcastStream::new(rx).filter_map(|msg| match msg {
        Ok(event) => {
            let json_data = serde_json::to_string(&event).unwrap_or_default();
            Some(Ok::<_, Infallible>(Event::default().data(json_data)))
        }
        Err(_) => None,
    });
    Sse::new(stream).keep_alive(KeepAlive::default())
}

pub async fn get_ping(State(state): State<Arc<AppState>>, Path(ip): Path<String>) -> Result<Json<Value>, ApiError> {
    let mut install = XanterellaInstall::new(state.xanterella.clone());
    install.xanterella.set_sender(state.tx.clone());
    install.set_ip(&ip);

    let result = tokio::task::spawn_blocking(move || install.ping()).await.map_err(|_| ApiError::InternalError)?;

    match result {
        Ok(_) => Ok(Json(json!({
            "status": "ok",
            "ip": ip,
        }))),
        Err(_) => Err(ApiError::InternalError),
    }
}

pub async fn wipe_config(State(state): State<Arc<AppState>>) -> Result<Json<Value>, ApiError> {
    let config = state.config.read().await;
    match remove_dir_all(&config.config_directory) {
        Ok(_) => Ok(Json(json!({
            "wipe": "success"
        }))),
        Err(err) => {
            eprintln!("Wipe-Fehler: {}", err);
            Err(ApiError::InternalError)
        }
    }
}

pub async fn health_check() -> impl IntoResponse {
    Json(json!({
        "status": "ok",
        "message": "Server is running",
    }))
}

pub async fn extract_configs(State(state): State<Arc<AppState>>) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: "Extract of Files".to_string(),
    });

    let config = state.config.read().await;
    let mut fs_data = FsData::new(&config.config_directory);
    fs_data.load().map_err(|err| {
        eprintln!("Extractions-Fehler: VFS Init Fehler: '{}'", err);
        ApiError::InternalError
    })?;

    let mut extractor = Nixtractor::new(&mut fs_data).await;

    let hosts = extractor.extract_hosts().await.map_err(|err| {
        eprintln!("Extractions-Fehler: Hosts: \n{}", err);
        ApiError::InternalError
    })?;
    let profiles = extractor.extract_profiles().await.map_err(|err| {
        eprintln!("Extractions-Fehler: Profiles: \n{}", err);
        ApiError::InternalError
    })?;
    let modules = extractor.extract_modules().await.map_err(|err| {
        eprintln!("Extractions-Fehler: Modules: \n{}", err);
        ApiError::InternalError
    })?;

    let templates = extractor.extract_templates().await.map_err(|err| {
        eprintln!("Extractions-Fehler: Templates: \n{}", err);
        ApiError::InternalError
    })?;
    let packages = extractor.extract_packages().await.map_err(|err| {
        eprintln!("Extractions-Fehler: Packages: \n{}", err);
        ApiError::InternalError
    })?;

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: "Extraction of Files".to_string(),
    });

    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: "Synchronise Config with DB".to_string(),
    });

    for h in &hosts {
        if let Err(e) = state.db.add_host(h).await {
            eprintln!("Sync-Fehler: Host '{}': {}", h.hostname, e);
        }
    }

    for p in &profiles {
        if let Err(e) = state.db.add_profile(p).await {
            eprintln!("Sync-Fehler: Profile '{}': {}", p.name, e);
        }
    }

    for m in &modules {
        if let Err(e) = state.db.add_modul(m).await {
            eprintln!("Sync-Fehler: Modul '{}': {}", m.name, e);
        }
    }

    for t in &templates {
        if let Err(e) = state.db.add_template(t).await {
            eprintln!("Sync-Fehler: Template '{}': {}", t.name, e);
        }
    }

    for p in &packages {
        if let Err(e) = state.db.add_package(p).await {
            eprintln!("Sync-Fehler: Package '{}': {}", p.name, e);
        }
    }

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: "Synchronisation of Files".to_string(),
    });

    Ok(Json(json!({
        "status": "success",
        "message": format!("Synchronisiert: {} Hosts, {} Profiles, {} Modules, {} Templates, {} Packages", hosts.len(), profiles.len(), modules.len(), templates.len(), packages.len())
    })))
}

pub async fn clear(State(state): State<Arc<AppState>>) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: "Clearing DB".to_string(),
    });

    let clear = state.db.clear().await.map_err(|err| {
        eprintln!("Clearing-Fehler: {}", err);
        ApiError::InternalError
    })?;

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: "Cleared DB".to_string(),
    });
    Ok(Json(json!({
        "status": "success",
        "message": clear,
    })))
}

#[cfg(test)]
mod tests {
    use xanterella_core::prolyxena::CreateHost;

    use super::*;
    use crate::test_helper::tests_utils::test_state;

    #[tokio::test]
    async fn test_api_clear_db() {
        let state = test_state().await;

        state
            .db
            .add_host(&CreateHost {
                hostname: "delete-me".into(),
                ip: "0.0.0.0".into(),
                system: "x86-64_linux".to_string(),
                remote_deploy: true,
                profiles: vec![],
                hardware: vec![],
                options: vec![],
                config: vec![],
                imports: vec![],
            })
            .await
            .unwrap();

        let app_state = State(state.clone());
        let res = clear(app_state).await;

        assert!(res.is_ok());

        let hosts = state.db.list_hosts().await.unwrap();
        assert!(hosts.is_empty());
    }
}
