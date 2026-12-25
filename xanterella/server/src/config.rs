use std::sync::Arc;

use axum::{Json, extract::State};
use serde_json::{Value, json};
use tokio::task::spawn_blocking;
use xanterella_core::xanterella::{EventFormat, EventState};

use crate::{ApiError, ApiResponse, ApiResponseStatus, AppState};

pub async fn check_config(State(state): State<Arc<AppState>>) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: "Checking Config".to_string(),
    });

    let mut xanterella = state.xanterella.clone();

    let config_dir = state.config.read().await.config_directory.clone();

    spawn_blocking(move || {
        xanterella.check_nix_flake(config_dir).map_err(|err| {
            eprintln!("Config-Fehler: Checking: {:#?}", err);

            ApiError::InternalError
        })?;

        Ok::<(), ApiError>(())
    })
    .await
    .map_err(|_err| ApiError::InternalError)??;

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: "Checked Config".to_string(),
    });

    Ok(Json(json!(ApiResponse {
        data: ApiResponseStatus::Success
    })))
}
