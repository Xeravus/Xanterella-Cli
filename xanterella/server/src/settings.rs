use std::sync::Arc;

use axum::{
    Json,
    extract::{Query, State},
};
use serde_json::json;
use xanterella_core::config::{AppSettingsChange, AppSettingsGet, SettingKey, SettingValue};

use crate::{ApiError, ApiResponse, ApiResponseStatus, AppState, NixChecking};

pub async fn get_setting(
    State(state): State<Arc<AppState>>,
    Query(query): Query<AppSettingsGet>,
) -> Result<Json<SettingValue>, ApiError> {
    let value = match query.setting {
        SettingKey::FlakeCheck => {
            let setting = state.settings.read().await;

            SettingValue::FlakeCheck(setting.nixchecking.clone())
        }
        SettingKey::GitProvider => {
            let config = state.config.read().await;

            SettingValue::GitProvider(config.git_provider.clone())
        }
        #[allow(unreachable_patterns)]
        _ => {
            return Err(ApiError::NotFound);
        }
    };

    Ok(Json(value))
}

pub async fn change_setting(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<AppSettingsChange>,
) -> Result<Json<serde_json::Value>, ApiError> {
    match payload.setting {
        SettingValue::FlakeCheck(checking) => {
            if matches!(checking, NixChecking::PauseFor(0)) {
                return Err(ApiError::InvalidInput("Pause has to be minimum 1 run long".into()));
            };

            let mut setting = state.settings.write().await;

            setting.nixchecking = checking;
        }
        #[allow(unreachable_patterns)]
        _ => {
            return Err(ApiError::NotFound);
        }
    };

    Ok(Json(json!(ApiResponse {
        data: ApiResponseStatus::Success
    })))
}
