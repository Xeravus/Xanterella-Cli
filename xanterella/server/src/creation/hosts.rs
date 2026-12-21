use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
};
use serde::Serialize;
use serde_json::{Value, json};
use xanterella_core::{
    database::db::DBHost,
    hashing::ImportOutcome,
    prolyxena::{CompareHash, CreateHost},
    xanterella::{EventFormat, EventState},
};

use crate::{ApiError, AppState, NixValuesExtract};

#[derive(Serialize)]
pub struct ApiHostsResponse {
    pub len: i64,
    pub hosts: Vec<HostsResponse>,
}

#[derive(Clone, Serialize)]
pub struct HostsResponse {
    pub id: i64,
    pub hostname: String,
    pub ip: String,
    pub system: String,
    pub remote_deploy: bool,
    pub profiles: String,
    pub hardware: String,
    pub options: String,
    pub config: String,
    pub imports: String,
    pub hash: Option<String>,
}

impl From<DBHost> for HostsResponse {
    fn from(db_host: DBHost) -> Self {
        Self {
            id: db_host.id,
            hostname: db_host.hostname,
            ip: db_host.ip,
            system: db_host.system,
            remote_deploy: db_host.remote_deploy,
            profiles: db_host.profiles.0.format_nix_values(),
            hardware: db_host.hardware.0.format_nix_values(),
            options: db_host.options.0.format_nix_values(),
            config: db_host.config.0.format_nix_values(),
            imports: db_host.imports.0.format_nix_values(),
            hash: db_host.hash,
        }
    }
}

pub async fn create_host(
    State(state): State<Arc<AppState>>, Json(payload): Json<CreateHost>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Add Host '{}'", payload.hostname),
    });
    state.db.add_host(&payload).await.map_err(|_| ApiError::InternalError)?;

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Host '{}' added", payload.hostname),
    });

    Ok(Json(json!({
        "status": "success",
        "hostname": payload.hostname
    })))
}

pub async fn update_host(
    State(state): State<Arc<AppState>>, Json(payload): Json<CreateHost>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Update Host '{}'", payload.hostname),
    });

    state.db.import_host(&payload).await.map_err(|_| ApiError::InternalError)?;

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Host '{}' updated", payload.hostname),
    });
    Ok(Json(json!({
        "status": "success",
        "hostname": payload.hostname,
    })))
}

pub async fn compare_host_hash(
    State(state): State<Arc<AppState>>, Json(payload): Json<CompareHash>,
) -> Result<Json<ImportOutcome>, ApiError> {
    Ok(Json(state.db.host_compare_hash(&payload.name, &payload.hash).await.map_err(|_| ApiError::InternalError)?))
}

pub async fn delete_host(
    State(state): State<Arc<AppState>>, Path(hostname): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Delete Host '{}'", hostname),
    });
    let deleted = state.db.delete_host(&hostname).await.map_err(|_| ApiError::InternalError)?;

    if deleted == 0 {
        return Err(ApiError::NotFound);
    }

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Host '{}' deleted", hostname),
    });
    Ok(Json(json!({
        "status": "success",
        "hostname": hostname
    })))
}

pub async fn list_hosts(State(state): State<Arc<AppState>>) -> Result<Json<ApiHostsResponse>, ApiError> {
    let hosts = state.db.list_hosts().await.map_err(|_| ApiError::InternalError)?;
    let len = hosts.len();
    let response: Vec<HostsResponse> = hosts.into_iter().map(HostsResponse::from).collect();
    Ok(Json(ApiHostsResponse {
        len: len.try_into().unwrap(),
        hosts: response,
    }))
}

pub async fn check_host(
    State(state): State<Arc<AppState>>, Path(hostname): Path<String>,
) -> Result<Json<DBHost>, ApiError> {
    let host = state.db.get_host(&hostname).await.map_err(|_| ApiError::InternalError)?;
    match host {
        Some(h) => Ok(Json(h)),
        None => Err(ApiError::NotFound),
    }
}

pub async fn host_add_profile(
    State(state): State<Arc<AppState>>, Path(hostname): Path<String>, Json(payload): Json<serde_json::Value>,
) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Add Profile to Host '{}'", hostname),
    });
    state.db.host_add_profile(&hostname, payload).await.map_err(|_| ApiError::InternalError)?;
    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Added Profile to Host '{}'", hostname),
    });
    Ok(Json(json!({
        "status": "success",
        "hostname": hostname,
    })))
}

pub async fn host_remove_profile(
    State(state): State<Arc<AppState>>, Path(hostname): Path<String>, Json(payload): Json<serde_json::Value>,
) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Remove Profile from Host '{}'", hostname),
    });
    state.db.host_remove_profile(&hostname, payload).await.map_err(|_| ApiError::InternalError)?;
    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Removed Profile from Host '{}'", hostname),
    });
    Ok(Json(json!({
        "status": "success",
        "hostname": hostname,
    })))
}

pub async fn host_add_option(
    State(state): State<Arc<AppState>>, Path(hostname): Path<String>, Json(payload): Json<serde_json::Value>,
) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Add Option to Host '{}'", hostname),
    });
    state.db.host_add_option(&hostname, payload).await.map_err(|_| ApiError::InternalError)?;
    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Added Option to Host '{}'", hostname),
    });
    Ok(Json(json!({
        "status": "success",
        "hostname": hostname,
    })))
}

pub async fn host_remove_option(
    State(state): State<Arc<AppState>>, Path(hostname): Path<String>, Json(payload): Json<serde_json::Value>,
) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Remove Option from Host '{}'", hostname),
    });
    state.db.host_remove_option(&hostname, payload).await.map_err(|_| ApiError::InternalError)?;
    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Removed Option from Host '{}'", hostname),
    });
    Ok(Json(json!({
        "status": "success",
        "hostname": hostname,
    })))
}

#[cfg(test)]
mod tests {

    use super::*;
    use crate::test_helper::tests_utils::test_state;

    #[tokio::test]
    async fn test_api_hosts_crud() {
        let state = test_state().await;
        let app_state = State(state.clone());

        let payload = Json(xanterella_core::prolyxena::CreateHost {
            hostname: "api-host".to_string(),
            ip: "10.0.0.1".to_string(),
            system: "x86-64_linux".to_string(),
            remote_deploy: true,
            profiles: vec![],
            hardware: vec![],
            options: vec![],
            config: vec![],
            imports: vec![],
        });
        let res_create = create_host(app_state.clone(), payload).await;
        assert!(res_create.is_ok());

        let list = list_hosts(app_state.clone()).await.unwrap();
        assert_eq!(list.len, 1);
        assert_eq!(list.hosts[0].hostname, "api-host");

        let check = check_host(app_state.clone(), Path("api-host".to_string())).await.unwrap();
        assert_eq!(check.hostname, "api-host");

        let _ = host_add_profile(app_state.clone(), Path("api-host".to_string()), Json(json!({"path": "test"}))).await;
        let check_prof = check_host(app_state.clone(), Path("api-host".to_string())).await.unwrap();
        assert_eq!(check_prof.profiles.0.len(), 1);

        let _ =
            host_remove_profile(app_state.clone(), Path("api-host".to_string()), Json(json!({"path": "test"}))).await;
        let check_prof_rm = check_host(app_state.clone(), Path("api-host".to_string())).await.unwrap();
        assert!(check_prof_rm.profiles.0.is_empty());

        let _ = host_add_option(app_state.clone(), Path("api-host".to_string()), Json(json!({"port": 80}))).await;
        let check_opt = check_host(app_state.clone(), Path("api-host".to_string())).await.unwrap();
        assert_eq!(check_opt.options.0.len(), 1);

        let _ = host_remove_option(app_state.clone(), Path("api-host".to_string()), Json(json!({"port": 80}))).await;
        let check_opt_rm = check_host(app_state.clone(), Path("api-host".to_string())).await.unwrap();
        assert!(check_opt_rm.options.0.is_empty());

        let res_del = delete_host(app_state.clone(), Path("api-host".to_string())).await;
        assert!(res_del.is_ok());

        let not_found = check_host(app_state.clone(), Path("api-host".to_string())).await;
        assert!(matches!(not_found, Err(ApiError::NotFound)));
    }

    #[tokio::test]
    async fn test_host_response_dto_fallbacks() {
        let tagged_val = json!({"Bool": true});
        let naked_map = json!({"enable": {"Bool": true}});
        let invalid_val = json!("unparsable_nonsense");

        let db_host = DBHost {
            hash: None,
            id: 1,
            hostname: "coverage-host".to_string(),
            ip: "127.0.0.1".to_string(),
            system: "x86-64_linux".to_string(),
            remote_deploy: true,
            profiles: sqlx::types::Json(vec![tagged_val]),
            hardware: sqlx::types::Json(vec![naked_map]),
            options: sqlx::types::Json(vec![invalid_val.clone()]),
            config: sqlx::types::Json(vec![invalid_val.clone()]),
            imports: sqlx::types::Json(vec![invalid_val]),
        };

        let response = HostsResponse::from(db_host);
        assert_eq!(response.profiles.trim(), "true");
        assert!(response.hardware.contains("enable"));
        assert!(response.hardware.contains("true"));
        assert!(response.hardware.contains('='));
        assert!(response.hardware.contains(';'));
        assert!(response.options.contains("Deserialisierungs-Fehler"));
        assert!(response.options.contains("unparsable_nonsense"));
    }
}
