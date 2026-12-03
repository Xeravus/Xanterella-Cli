use std::sync::Arc;

use axum::{Json, extract::State};
use serde::{Deserialize, Serialize};
use serde_json::json;
use xanterella_core::xanterella::{EventFormat, EventState};

use crate::{ApiError, AppState, NixChecking};

#[derive(Serialize, Deserialize)]
pub struct ApiSettingsNixChecking {
    pub nixchecking: NixChecking,
}

pub async fn change_nix_checking(
    State(state): State<Arc<AppState>>, Json(payload): Json<ApiSettingsNixChecking>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: "Change Setting: Nix Checking".to_string(),
    });

    let mut settings = state.settings.write().await;
    settings.nixchecking = payload.nixchecking;

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: "Changed Setting: Nix Checking".to_string(),
    });
    Ok(Json(json!({
        "status": "success",
        "setting": "Nix Checking"
    })))
}

pub async fn get_nix_checking(State(state): State<Arc<AppState>>) -> Result<Json<serde_json::Value>, ApiError> {
    let settings = state.settings.write().await;
    Ok(Json(json!({
        "nixchecking": settings.nixchecking,
    })))
}
