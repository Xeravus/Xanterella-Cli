use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
};
use prolyxena::engine::generator::generate::IntoNixValue;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use xanterella_core::{
    database::db::DBTemplate,
    hashing::ImportOutcome,
    prolyxena::{CompareHash, CreateTemplate},
    xanterella::{EventFormat, EventState},
};

use crate::{ApiError, ApiResponse, AppState, NixValuesExtract, log_err};

#[derive(Serialize)]
pub struct ApiTemplatesResponse {
    pub len: i64,
    pub templates: Vec<TemplatesResponse>,
}

#[derive(Serialize)]
pub struct TemplatesResponse {
    pub id: i64,
    pub name: String,
    pub path: String,
    pub config: String,
    pub hash: Option<String>,
}

impl TryFrom<DBTemplate> for TemplatesResponse {
    type Error = ApiError;

    fn try_from(db_template: DBTemplate) -> Result<Self, Self::Error> {
        Ok(Self {
            id: db_template.id,
            name: db_template.name,
            path: db_template.path,
            config: db_template.config.0.format_nix_values().map_err(|err| ApiError::Unprocessable(err.to_string()))?,
            hash: db_template.hash,
        })
    }
}

#[derive(Deserialize)]
pub struct TemplatesRequest {
    pub source: String,
    pub hash: Option<String>,
}

pub async fn create_template(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreateTemplate>,
) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Add Template '{}'", payload.name),
    });

    state.db.add_template(&payload).await.map_err(log_err!("Templates", "Failed to create template"))?;

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Template '{}' added", payload.name),
    });

    Ok(Json(json!(ApiResponse {
        data: payload.name
    })))
}

pub async fn update_template(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreateTemplate>,
) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Update Template '{}'", payload.name),
    });

    state.db.import_template(&payload).await.map_err(log_err!("Templates", "Failed to update temlate"))?;

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Template '{}' updated", payload.name),
    });

    Ok(Json(json!(ApiResponse {
        data: payload.name
    })))
}

pub async fn compare_template_hash(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CompareHash>,
) -> Result<Json<ImportOutcome>, ApiError> {
    Ok(Json(
        state
            .db
            .template_compare_hash(&payload.name, &payload.hash)
            .await
            .map_err(log_err!("Templates", "Failed to compare hashes"))?,
    ))
}

pub async fn delete_template(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Delete Template '{}'", name),
    });

    let deleted = state.db.delete_template(&name).await.map_err(log_err!("Templates", "Failed to delete template"))?;

    if deleted == 0 {
        return Err(ApiError::NotFound);
    }

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Template '{}' deleted", name),
    });

    Ok(Json(json!(ApiResponse {
        data: name
    })))
}

pub async fn list_templates(State(state): State<Arc<AppState>>) -> Result<Json<ApiTemplatesResponse>, ApiError> {
    let templates = state.db.list_templates().await.map_err(log_err!("Templates", "Failed to fetch templates"))?;

    let len = templates.len();

    let response: Vec<TemplatesResponse> =
        templates.into_iter().map(TemplatesResponse::try_from).collect::<Result<Vec<TemplatesResponse>, ApiError>>()?;

    Ok(Json(ApiTemplatesResponse {
        len: len.try_into().unwrap(),
        templates: response,
    }))
}

pub async fn check_template(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> Result<Json<DBTemplate>, ApiError> {
    let template = state.db.get_template(&name).await.map_err(log_err!("Templates", "Failed to fetch template"))?;

    match template {
        Some(t) => Ok(Json(t)),
        None => Err(ApiError::NotFound),
    }
}

pub async fn get_template_source(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let source = TemplatesResponse::try_from(
        state
            .db
            .get_template(&name)
            .await
            .map_err(log_err!("Templates", "Failed to get source"))?
            .ok_or(ApiError::NotFound)?,
    )?;

    Ok(Json(json!({
        "source": source.config,
        "hash": source.hash,
    })))
}

pub async fn put_template_source(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
    Json(payload): Json<TemplatesRequest>,
) -> Result<Json<Value>, ApiError> {
    let source = state
        .db
        .get_template(&name)
        .await
        .map_err(log_err!("Templates", "Failed to get source"))?
        .ok_or(ApiError::NotFound)?;

    let edited_config = payload
        .source
        .into_nix()
        .map_err(|err| ApiError::Unprocessable(err.to_string()))?
        .ok_or_else(|| ApiError::Unprocessable("Das Template ist leer.".into()))?;

    let edited_template = CreateTemplate {
        name: source.name,
        path: source.path,
        config: vec![serde_json::json!(edited_config)],
    };

    let hash = state
        .db
        .save_template_hash(source.id, payload.hash.as_deref(), &edited_template)
        .await
        .map_err(log_err!("Templates", "Failed to save template"))?
        .ok_or(ApiError::Conflict)?;

    Ok(Json(json!({
        "status": "success",
        "hash": hash,
    })))
}
