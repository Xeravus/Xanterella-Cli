use std::sync::Arc;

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

use crate::{ApiError, AppState};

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
    let last_id = state.db.get_last_generation().await.map_err(|err| {
        eprintln!("DB-Error: Could not extract last ID of all generations: {}", err);

        ApiError::InternalError
    })?;

    let last_id = match last_id {
        Some(id) => id + 1,
        None => 0,
    };

    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Start Run '{}'", last_id),
    });

    state.db.add_generation().await.map_err(|err| {
        eprintln!("DB-Error: Could not create new run/generation: {}", err);

        ApiError::InternalError
    })?;

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Started Run '{}'", last_id),
    });

    Ok(Json(json!({
        "status": "success",
        "id": last_id,
    })))
}

pub async fn list_generations(State(state): State<Arc<AppState>>) -> Result<Json<ApiGenerationResponse>, ApiError> {
    let generations = state.db.list_generations().await.map_err(|_| ApiError::InternalError)?;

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
    state.db.update_generation_status(payload.id, &payload.status).await.map_err(|err| {
        eprintln!(
            "DB-Error: Could not update run/generation '{}' from 'started' to '{}': {}",
            payload.id,
            payload.status.to_str(),
            err
        );

        ApiError::InternalError
    })?;

    let _ = state.tx.send(EventFormat {
        state: EventState::Action,
        step: format!("Changes Generation '{}' to '{}'", payload.id, payload.status.to_str()),
    });

    Ok(Json(json!({
        "status": "success",
        "id": payload.id,
        "new_status": &payload.status.to_string(),
    })))
}

pub async fn check_generation(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> Result<Json<DBGeneration>, ApiError> {
    let generation = state.db.get_generation(id).await.map_err(|_| ApiError::InternalError)?;

    match generation {
        Some(g) => Ok(Json(g)),
        None => Err(ApiError::NotFound),
    }
}
