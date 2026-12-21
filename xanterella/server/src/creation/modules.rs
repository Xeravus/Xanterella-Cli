use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
};
use serde::Serialize;
use serde_json::{Value, json};
use xanterella_core::{
    database::db::DBModul,
    hashing::ImportOutcome,
    prolyxena::{CompareHash, CreateModul},
    xanterella::{EventFormat, EventState},
};

use crate::{ApiError, AppState, NixValuesExtract};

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

impl From<DBModul> for ModulesResponse {
    fn from(db_modul: DBModul) -> Self {
        Self {
            id: db_modul.id,
            name: db_modul.name,
            desc: db_modul.desc,
            category: db_modul.category,
            options: db_modul.options.0.format_nix_values(),
            config: db_modul.config.0.format_nix_values(),
            hash: db_modul.hash,
        }
    }
}

pub async fn create_modul(
    State(state): State<Arc<AppState>>, Json(payload): Json<CreateModul>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Add Modul '{}'", payload.name),
    });
    state.db.add_modul(&payload).await.map_err(|_| ApiError::InternalError)?;

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Modul '{}' added", payload.name),
    });

    Ok(Json(json!({
        "status": "success",
        "modulname": payload.name
    })))
}

pub async fn update_modul(
    State(state): State<Arc<AppState>>, Json(payload): Json<CreateModul>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Update Modul '{}'", payload.name),
    });

    state.db.import_modul(&payload).await.map_err(|_| ApiError::InternalError)?;

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Modul '{}' updated", payload.name),
    });
    Ok(Json(json!({
        "status": "success",
        "modulname": payload.name,
    })))
}

pub async fn compare_modul_hash(
    State(state): State<Arc<AppState>>, Json(payload): Json<CompareHash>,
) -> Result<Json<ImportOutcome>, ApiError> {
    Ok(Json(state.db.modul_compare_hash(&payload.name, &payload.hash).await.map_err(|_| ApiError::InternalError)?))
}

pub async fn delete_modul(
    State(state): State<Arc<AppState>>, Path(name): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Delete Modul '{}'", name),
    });
    let deleted = state.db.delete_modul(&name).await.map_err(|_| ApiError::InternalError)?;

    if deleted == 0 {
        return Err(ApiError::NotFound);
    }

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Modul '{}' deleted", name),
    });
    Ok(Json(json!({
        "status": "success",
        "modulname": name
    })))
}

pub async fn list_modules(State(state): State<Arc<AppState>>) -> Result<Json<ApiModulesResponse>, ApiError> {
    let modules = state.db.list_modules().await.map_err(|_| ApiError::InternalError)?;
    let len = modules.len();
    let response: Vec<ModulesResponse> = modules.into_iter().map(ModulesResponse::from).collect();
    Ok(Json(ApiModulesResponse {
        len: len.try_into().unwrap(),
        modules: response,
    }))
}

pub async fn check_modul(
    State(state): State<Arc<AppState>>, Path(name): Path<String>,
) -> Result<Json<DBModul>, ApiError> {
    let modul = state.db.get_modul(&name).await.map_err(|_| ApiError::InternalError)?;
    match modul {
        Some(h) => Ok(Json(h)),
        None => Err(ApiError::NotFound),
    }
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
