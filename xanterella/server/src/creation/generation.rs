use std::{collections::HashMap, sync::Arc};

use axum::{
    Json,
    extract::{Path, State},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use xanterella_core::{
    database::db::{DBGeneration, GenerationStatus},
    xanterella::{EventFormat, EventState},
};

use crate::{ApiError, ApiResponse, AppState, log_err};

#[derive(Serialize)]
pub struct ApiGenerationResponse {
    pub len: i64,
    pub generations: Vec<GenerationsResponse>,
}

#[derive(Clone, Serialize)]
pub struct GenerationsResponse {
    pub id: i64,
    pub date: i64,
    pub status: String,
}

#[derive(Serialize, Deserialize)]
pub struct GenerationUpdate {
    pub id: i64,
    pub status: GenerationStatus,
}

impl From<DBGeneration> for GenerationsResponse {
    fn from(db_generation: DBGeneration) -> Self {
        Self {
            id: db_generation.id,
            date: db_generation.date,
            status: db_generation.status.to_string(),
        }
    }
}

pub async fn create_generation(State(state): State<Arc<AppState>>) -> Result<Json<serde_json::Value>, ApiError> {
    let id = state.db.add_generation().await.map_err(log_err!("Generations", "Failed to add generation"))?;

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Started Run '{}'", id),
    });

    Ok(Json(json!(ApiResponse {
        data: id
    })))
}

pub async fn list_generations(State(state): State<Arc<AppState>>) -> Result<Json<ApiGenerationResponse>, ApiError> {
    let generations =
        state.db.list_generations().await.map_err(log_err!("Generations", "Failed to fetch generations"))?;

    let len = generations.len();

    let response: Vec<GenerationsResponse> = generations.into_iter().map(GenerationsResponse::from).collect();

    Ok(Json(ApiGenerationResponse {
        len: len.try_into().unwrap(),
        generations: response,
    }))
}

pub async fn update_generation(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<GenerationUpdate>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let affected = state.db.update_generation_status(payload.id, &payload.status).await.map_err(log_err!(
        "Generations",
        "Failed to update generation",
        payload.id,
        payload.status.to_str()
    ))?;

    if affected == 0 {
        return Err(ApiError::Conflict);
    } else if affected > 1 {
        return Err(ApiError::InternalError);
    }

    let _ = state.tx.send(EventFormat {
        state: EventState::Action,
        step: format!("Changes Generation '{}' to '{}'", payload.id, payload.status.to_str()),
    });

    Ok(Json(json!(ApiResponse {
        data: HashMap::from([
            (String::from("id"), payload.id.to_string()),
            (String::from("New_Status"), payload.status.to_string())
        ])
    })))
}

pub async fn check_generation(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> Result<Json<DBGeneration>, ApiError> {
    let generation =
        state.db.get_generation(id).await.map_err(log_err!("Generations", "Failed to fetch generation"))?;

    match generation {
        Some(g) => Ok(Json(g)),
        None => Err(ApiError::NotFound),
    }
}
