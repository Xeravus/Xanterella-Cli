use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
};
use prolyxena::engine::generator::generate::IntoNixValue;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use xanterella_core::{
    database::db::DBHost,
    hashing::ImportOutcome,
    prolyxena::{CompareHash, CreateHost},
    xanterella::{EventFormat, EventState},
};

use crate::{ApiError, ApiResponse, AppState, NixValuesExtract, log_err};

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

impl TryFrom<DBHost> for HostsResponse {
    type Error = ApiError;

    fn try_from(db_host: DBHost) -> Result<Self, Self::Error> {
        Ok(Self {
            id: db_host.id,
            hostname: db_host.hostname,
            ip: db_host.ip,
            system: db_host.system,
            remote_deploy: db_host.remote_deploy,
            profiles: db_host.profiles.0.format_nix_values().map_err(|err| ApiError::Unprocessable(err.to_string()))?,
            hardware: db_host.hardware.0.format_nix_values().map_err(|err| ApiError::Unprocessable(err.to_string()))?,
            options: db_host.options.0.format_nix_values().map_err(|err| ApiError::Unprocessable(err.to_string()))?,
            config: db_host.config.0.format_nix_values().map_err(|err| ApiError::Unprocessable(err.to_string()))?,
            imports: db_host.imports.0.format_nix_values().map_err(|err| ApiError::Unprocessable(err.to_string()))?,
            hash: db_host.hash,
        })
    }
}

#[derive(Serialize, Deserialize)]
pub struct HostsRequest {
    pub source: String,
    pub hash: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HostsSourceFields {
    Profiles,
    Hardware,
    Options,
    Config,
    Imports,
}

pub async fn create_host(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreateHost>,
) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Add Host '{}'", payload.hostname),
    });

    state.db.add_host(&payload).await.map_err(log_err!("Hosts", "Failed to add host"))?;

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Host '{}' added", payload.hostname),
    });

    Ok(Json(json!(ApiResponse {
        data: payload.hostname
    })))
}

pub async fn update_host(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreateHost>,
) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Update Host '{}'", payload.hostname),
    });

    state.db.import_host(&payload).await.map_err(log_err!("Hosts", "Failed to update host"))?;

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Host '{}' updated", payload.hostname),
    });

    Ok(Json(json!(ApiResponse {
        data: payload.hostname
    })))
}

pub async fn compare_host_hash(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CompareHash>,
) -> Result<Json<ImportOutcome>, ApiError> {
    Ok(Json(
        state
            .db
            .host_compare_hash(&payload.name, &payload.hash)
            .await
            .map_err(log_err!("Hosts", "Failed to compare hashes"))?,
    ))
}

pub async fn delete_host(
    State(state): State<Arc<AppState>>,
    Path(hostname): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Delete Host '{}'", hostname),
    });

    let deleted = state.db.delete_host(&hostname).await.map_err(log_err!("Hosts", "Failed to delete host"))?;

    if deleted == 0 {
        return Err(ApiError::NotFound);
    }

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Host '{}' deleted", hostname),
    });

    Ok(Json(json!(ApiResponse {
        data: hostname
    })))
}

pub async fn list_hosts(State(state): State<Arc<AppState>>) -> Result<Json<ApiHostsResponse>, ApiError> {
    let hosts = state.db.list_hosts().await.map_err(log_err!("Hosts", "Failed to fetch hosts"))?;

    let len = hosts.len();

    let response: Vec<HostsResponse> =
        hosts.into_iter().map(HostsResponse::try_from).collect::<Result<Vec<HostsResponse>, ApiError>>()?;

    Ok(Json(ApiHostsResponse {
        len: len.try_into().unwrap(),
        hosts: response,
    }))
}

pub async fn check_host(
    State(state): State<Arc<AppState>>,
    Path(hostname): Path<String>,
) -> Result<Json<DBHost>, ApiError> {
    let host = state.db.get_host(&hostname).await.map_err(log_err!("Hosts", "Failed to fetch host"))?;

    match host {
        Some(h) => Ok(Json(h)),
        None => Err(ApiError::NotFound),
    }
}

pub async fn host_add_profile(
    State(state): State<Arc<AppState>>,
    Path(hostname): Path<String>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Add Profile to Host '{}'", hostname),
    });

    state.db.host_add_profile(&hostname, payload).await.map_err(log_err!("Hosts", "Failed to add Profile to host"))?;

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Added Profile to Host '{}'", hostname),
    });

    Ok(Json(json!(ApiResponse {
        data: hostname
    })))
}

pub async fn host_remove_profile(
    State(state): State<Arc<AppState>>,
    Path(hostname): Path<String>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Remove Profile from Host '{}'", hostname),
    });

    state
        .db
        .host_remove_profile(&hostname, payload)
        .await
        .map_err(log_err!("Hosts", "Failed to remote Profile from host"))?;

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Removed Profile from Host '{}'", hostname),
    });

    Ok(Json(json!(ApiResponse {
        data: hostname
    })))
}

pub async fn host_add_option(
    State(state): State<Arc<AppState>>,
    Path(hostname): Path<String>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Add Option to Host '{}'", hostname),
    });

    state.db.host_add_option(&hostname, payload).await.map_err(log_err!("Hosts", "Failed to add Option to host"))?;

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Added Option to Host '{}'", hostname),
    });

    Ok(Json(json!(ApiResponse {
        data: hostname
    })))
}

pub async fn host_remove_option(
    State(state): State<Arc<AppState>>,
    Path(hostname): Path<String>,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Remove Option from Host '{}'", hostname),
    });

    state
        .db
        .host_remove_option(&hostname, payload)
        .await
        .map_err(log_err!("Hosts", "Failed to remove Option from host"))?;

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Removed Option from Host '{}'", hostname),
    });

    Ok(Json(json!(ApiResponse {
        data: hostname
    })))
}

pub async fn get_host_source(
    State(state): State<Arc<AppState>>,
    Path((name, field)): Path<(String, HostsSourceFields)>,
) -> Result<Json<Value>, ApiError> {
    let source_host = HostsResponse::try_from(
        state.db.get_host(&name).await.map_err(log_err!("Hosts", "Failed to get source"))?.ok_or(ApiError::NotFound)?,
    )?;

    let source = match field {
        HostsSourceFields::Profiles => source_host.profiles,
        HostsSourceFields::Hardware => source_host.hardware,
        HostsSourceFields::Options => source_host.options,
        HostsSourceFields::Config => source_host.config,
        HostsSourceFields::Imports => source_host.imports,
    };

    Ok(Json(json!({
        "source": source,
        "hash": source_host.hash,
    })))
}

pub async fn put_host_source(
    State(state): State<Arc<AppState>>,
    Path((name, field)): Path<(String, HostsSourceFields)>,
    Json(payload): Json<HostsRequest>,
) -> Result<Json<Value>, ApiError> {
    let source =
        state.db.get_host(&name).await.map_err(log_err!("Hosts", "Failed to get source"))?.ok_or(ApiError::NotFound)?;

    let edited_config = payload
        .source
        .into_nix()
        .map_err(|err| ApiError::Unprocessable(err.to_string()))?
        .ok_or_else(|| ApiError::Unprocessable("Der Host ist leer.".into()))?;

    let edited_host = match field {
        HostsSourceFields::Profiles => CreateHost {
            hostname: name,
            ip: source.ip,
            system: source.system,
            remote_deploy: source.remote_deploy,
            profiles: vec![serde_json::json!(edited_config)],
            hardware: source.hardware.to_vec(),
            options: source.options.to_vec(),
            config: source.config.to_vec(),
            imports: source.imports.to_vec(),
        },
        HostsSourceFields::Hardware => CreateHost {
            hostname: name,
            ip: source.ip,
            system: source.system,
            remote_deploy: source.remote_deploy,
            profiles: source.profiles.to_vec(),
            hardware: vec![serde_json::json!(edited_config)],
            options: source.options.to_vec(),
            config: source.config.to_vec(),
            imports: source.imports.to_vec(),
        },
        HostsSourceFields::Options => CreateHost {
            hostname: name,
            ip: source.ip,
            system: source.system,
            remote_deploy: source.remote_deploy,
            profiles: source.profiles.to_vec(),
            hardware: source.hardware.to_vec(),
            options: vec![serde_json::json!(edited_config)],
            config: source.config.to_vec(),
            imports: source.imports.to_vec(),
        },
        HostsSourceFields::Config => CreateHost {
            hostname: name,
            ip: source.ip,
            system: source.system,
            remote_deploy: source.remote_deploy,
            profiles: source.profiles.to_vec(),
            hardware: source.hardware.to_vec(),
            options: source.options.to_vec(),
            config: vec![serde_json::json!(edited_config)],
            imports: source.imports.to_vec(),
        },
        HostsSourceFields::Imports => CreateHost {
            hostname: name,
            ip: source.ip,
            system: source.system,
            remote_deploy: source.remote_deploy,
            profiles: source.profiles.to_vec(),
            hardware: source.hardware.to_vec(),
            options: source.options.to_vec(),
            config: source.config.to_vec(),
            imports: vec![serde_json::json!(edited_config)],
        },
    };

    let hash = state
        .db
        .save_host_hash(source.id, payload.hash.as_deref(), &edited_host)
        .await
        .map_err(log_err!("Hosts", "Failed to save host"))?
        .ok_or(ApiError::Conflict)?;

    Ok(Json(json!({
        "status": "success",
        "hash": hash,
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

        let _ = host_add_profile(app_state.clone(), Path("api-host".to_string()), Json(json!({"Str": "test"}))).await;

        let check_prof = check_host(app_state.clone(), Path("api-host".to_string())).await.unwrap();

        assert_eq!(check_prof.profiles.0.len(), 1);

        let _ =
            host_remove_profile(app_state.clone(), Path("api-host".to_string()), Json(json!({"Str": "test"}))).await;

        let check_prof_rm = check_host(app_state.clone(), Path("api-host".to_string())).await.unwrap();

        assert!(check_prof_rm.profiles.0.is_empty());

        let _ =
            host_add_option(app_state.clone(), Path("api-host".to_string()), Json(json!({"enabled": {"Bool": true}})))
                .await;

        let check_opt = check_host(app_state.clone(), Path("api-host".to_string())).await.unwrap();

        assert_eq!(check_opt.options.0.len(), 1);

        let _ = host_remove_option(
            app_state.clone(),
            Path("api-host".to_string()),
            Json(json!({"enabled": {"Bool": true}})),
        )
        .await;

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
            options: sqlx::types::Json(vec![]),
            config: sqlx::types::Json(vec![]),
            imports: sqlx::types::Json(vec![]),
        };

        let mut invalid_host = db_host.clone();

        invalid_host.options.0.push(invalid_val);

        assert!(matches!(HostsResponse::try_from(invalid_host), Err(ApiError::Unprocessable(_))));

        let response = HostsResponse::try_from(db_host).unwrap();

        assert_eq!(response.profiles.trim(), "true");

        assert!(response.hardware.contains("enable"));

        assert!(response.hardware.contains("true"));

        assert!(response.hardware.contains('='));

        assert!(response.hardware.contains(';'));
    }
}
