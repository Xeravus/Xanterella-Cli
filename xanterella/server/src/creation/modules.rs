use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
};
use prolyxena::engine::generator::generate::IntoNixValue;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use xanterella_core::{
    database::db::DBModul,
    hashing::ImportOutcome,
    prolyxena::{CompareHash, CreateModul},
    xanterella::{EventFormat, EventState},
};

use crate::{ApiError, ApiResponse, AppState, NixValuesExtract, log_err};

#[derive(Serialize)]
pub struct ApiModulesResponse {
    pub len: i64,
    pub modules: Vec<ModulesResponse>,
}

#[derive(Serialize)]
pub struct ModulesResponse {
    pub id: i64,
    pub name: String,
    pub desc: String,
    pub category: String,
    pub options: String,
    pub config: String,
    pub hash: Option<String>,
}

impl TryFrom<DBModul> for ModulesResponse {
    type Error = ApiError;

    fn try_from(db_modul: DBModul) -> Result<Self, Self::Error> {
        Ok(Self {
            id: db_modul.id,
            name: db_modul.name,
            desc: db_modul.desc,
            category: db_modul.category,
            options: db_modul.options.0.format_nix_values().map_err(|err| ApiError::Unprocessable(err.to_string()))?,
            config: db_modul.config.0.format_nix_values().map_err(|err| ApiError::Unprocessable(err.to_string()))?,
            hash: db_modul.hash,
        })
    }
}

#[derive(Serialize, Deserialize)]
pub struct ModulesRequest {
    pub source: String,
    pub hash: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModulesSourceField {
    Options,
    Config,
}

pub async fn create_modul(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreateModul>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Add Modul '{}'", payload.name),
    });

    state.db.add_modul(&payload).await.map_err(log_err!("Modules", "Failed to create modul"))?;

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Modul '{}' added", payload.name),
    });

    Ok(Json(json!(ApiResponse {
        data: payload.name
    })))
}

pub async fn update_modul(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreateModul>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Update Modul '{}'", payload.name),
    });

    state.db.import_modul(&payload).await.map_err(log_err!("Modules", "Failed to update modul"))?;

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Modul '{}' updated", payload.name),
    });

    Ok(Json(json!(ApiResponse {
        data: payload.name
    })))
}

pub async fn compare_modul_hash(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CompareHash>,
) -> Result<Json<ImportOutcome>, ApiError> {
    Ok(Json(
        state
            .db
            .modul_compare_hash(&payload.name, &payload.hash)
            .await
            .map_err(log_err!("Modules", "Failed to compare hashes"))?,
    ))
}

pub async fn delete_modul(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Delete Modul '{}'", name),
    });

    let deleted = state.db.delete_modul(&name).await.map_err(log_err!("Modules", "Failed to delete modul"))?;

    if deleted == 0 {
        return Err(ApiError::NotFound);
    }

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Modul '{}' deleted", name),
    });

    Ok(Json(json!(ApiResponse {
        data: name
    })))
}

pub async fn list_modules(State(state): State<Arc<AppState>>) -> Result<Json<ApiModulesResponse>, ApiError> {
    let modules = state.db.list_modules().await.map_err(log_err!("Modules", "Failed to fetch modules"))?;

    let len = modules.len();

    let response: Vec<ModulesResponse> =
        modules.into_iter().map(ModulesResponse::try_from).collect::<Result<Vec<ModulesResponse>, ApiError>>()?;

    Ok(Json(ApiModulesResponse {
        len: len.try_into().unwrap(),
        modules: response,
    }))
}

pub async fn check_modul(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> Result<Json<DBModul>, ApiError> {
    let modul = state.db.get_modul(&name).await.map_err(log_err!("Modules", "Failed to fetch modul"))?;

    match modul {
        Some(h) => Ok(Json(h)),
        None => Err(ApiError::NotFound),
    }
}

pub async fn get_modul_source(
    State(state): State<Arc<AppState>>,
    Path((name, field)): Path<(String, ModulesSourceField)>,
) -> Result<Json<Value>, ApiError> {
    let source_modul = ModulesResponse::try_from(
        state
            .db
            .get_modul(&name)
            .await
            .map_err(log_err!("Modules", "Failed to get source"))?
            .ok_or(ApiError::NotFound)?,
    )?;

    let source = match field {
        ModulesSourceField::Options => source_modul.options,
        ModulesSourceField::Config => source_modul.config,
    };

    Ok(Json(json!({
        "source": source,
        "hash": source_modul.hash,
    })))
}

pub async fn put_modul_source(
    State(state): State<Arc<AppState>>,
    Path((name, field)): Path<(String, ModulesSourceField)>,
    Json(payload): Json<ModulesRequest>,
) -> Result<Json<Value>, ApiError> {
    let source = state
        .db
        .get_modul(&name)
        .await
        .map_err(log_err!("Modules", "Failed to get source"))?
        .ok_or(ApiError::NotFound)?;

    let edited_config = payload
        .source
        .into_nix()
        .map_err(|err| ApiError::Unprocessable(err.to_string()))?
        .ok_or_else(|| ApiError::Unprocessable("Das Modul ist leer.".into()))?;

    let edited_modul = match field {
        ModulesSourceField::Options => CreateModul {
            name: source.name,
            desc: source.desc,
            category: source.category,
            options: vec![serde_json::json!(edited_config)],
            config: source.config.to_vec(),
        },
        ModulesSourceField::Config => CreateModul {
            name: source.name,
            desc: source.desc,
            category: source.category,
            options: source.options.to_vec(),
            config: vec![serde_json::json!(edited_config)],
        },
    };

    let hash = state
        .db
        .save_modul_hash(source.id, payload.hash.as_deref(), &edited_modul)
        .await
        .map_err(log_err!("Modules", "Faiiled to save modul"))?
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
    async fn test_api_modules_crud() {
        let state = test_state().await;

        let app_state = State(state.clone());

        let payload = Json(xanterella_core::prolyxena::CreateModul {
            name: "api-modul".to_string(),
            desc: "Test API Modul".to_string(),
            category: "api-tests".to_string(),
            options: vec![],
            config: vec![],
        });

        let res_create = create_modul(app_state.clone(), payload).await;

        assert!(res_create.is_ok());

        let list = list_modules(app_state.clone()).await.unwrap();

        assert_eq!(list.len, 1);

        assert_eq!(list.modules[0].name, "api-modul");

        let check = check_modul(app_state.clone(), Path("api-modul".to_string())).await.unwrap();

        assert_eq!(check.name, "api-modul");

        let res_del = delete_modul(app_state.clone(), Path("api-modul".to_string())).await;

        assert!(res_del.is_ok());
    }
}
