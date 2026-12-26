use std::sync::Arc;

use axum::{Json, extract::State};
use serde::Deserialize;
use serde_json::{Value, json};
use xanterella_core::xanterella::{EventFormat, EventState};

use crate::{ApiError, ApiResponse, ApiResponseStatus, AppState};

#[derive(Deserialize)]
pub struct DeployPayload {
    pub hosts: Vec<String>,
}

pub async fn deploy_all(State(state): State<Arc<AppState>>) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: "Deploying all".to_string(),
    });

    let mut xanterella = state.xanterella.clone();

    let config_dir = state.config.read().await.config_directory.clone();

    tokio::spawn(async move {
        let deploy =
            tokio::task::spawn_blocking(move || xanterella.colmena_apply::<&str, String>(&[], config_dir)).await;

        match deploy {
            Ok(Ok(_)) => {
                let _ = state.tx.send(EventFormat {
                    state: EventState::Finish,
                    step: "Deployed all".to_string(),
                });
            }
            Ok(Err(err)) => {
                let _ = state.tx.send(EventFormat {
                    state: EventState::Failed,
                    step: format!("Deployment Failed: {:?}", err),
                });
            }
            Err(_) => {
                let _ = state.tx.send(EventFormat {
                    state: EventState::Failed,
                    step: "Internal Error".to_string(),
                });
            }
        }
    });

    Ok(Json(json!(ApiResponse {
        data: ApiResponseStatus::Success
    })))
}

pub async fn deploy_selected(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<DeployPayload>,
) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: "Deploying selected".to_string(),
    });

    let mut xanterella = state.xanterella.clone();

    let config_dir = state.config.read().await.config_directory.clone();

    tokio::spawn(async move {
        let deploy = tokio::task::spawn_blocking(move || xanterella.colmena_apply(&payload.hosts, config_dir)).await;

        match deploy {
            Ok(Ok(_)) => {
                let _ = state.tx.send(EventFormat {
                    state: EventState::Finish,
                    step: "Deployed selected".to_string(),
                });
            }
            Ok(Err(err)) => {
                let _ = state.tx.send(EventFormat {
                    state: EventState::Failed,
                    step: format!("Deployment Failed: {:?}", err),
                });
            }
            Err(_) => {
                let _ = state.tx.send(EventFormat {
                    state: EventState::Failed,
                    step: "Internal Error".to_string(),
                });
            }
        }
    });

    Ok(Json(json!(ApiResponse {
        data: ApiResponseStatus::Success
    })))
}
