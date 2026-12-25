use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
};
use prolyxena::engine::generator::generate::IntoNixValue;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use xanterella_core::{
    database::db::DBProfile,
    hashing::ImportOutcome,
    prolyxena::{CompareHash, CreateProfile},
    xanterella::{EventFormat, EventState},
};

use crate::{ApiError, ApiResponse, AppState, NixValuesExtract, log_err};

#[derive(Serialize)]
pub struct ApiProfilesResponse {
    pub len: i64,
    pub profiles: Vec<ProfilesResponse>,
}

#[derive(Clone, Serialize)]
pub struct ProfilesResponse {
    pub id: i64,
    pub name: String,
    pub dir: String,
    pub options: String,
    pub hash: Option<String>,
}

impl TryFrom<DBProfile> for ProfilesResponse {
    type Error = ApiError;

    fn try_from(db_profile: DBProfile) -> Result<Self, Self::Error> {
        Ok(Self {
            id: db_profile.id,
            name: db_profile.name,
            dir: db_profile.dir,
            options: db_profile
                .options
                .0
                .format_nix_values()
                .map_err(|err| ApiError::Unprocessable(err.to_string()))?,
            hash: db_profile.hash,
        })
    }
}

#[derive(Serialize, Deserialize)]
pub struct ProfilesRequest {
    pub source: String,
    pub hash: Option<String>,
}

pub async fn create_profile(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreateProfile>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Add Profile '{}'", payload.name),
    });

    state.db.add_profile(&payload).await.map_err(log_err!("Profiles", "Failed to add profile"))?;

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Profile '{}' added", payload.name),
    });

    Ok(Json(json!(ApiResponse {
        data: payload.name
    })))
}

pub async fn update_profile(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreateProfile>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Update Profile '{}'", payload.name),
    });

    state.db.import_profile(&payload).await.map_err(log_err!("Profiles", "Failed to update profile"))?;

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Profile '{}' updated", payload.name),
    });

    Ok(Json(json!(ApiResponse {
        data: payload.name
    })))
}

pub async fn compare_profile_hash(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CompareHash>,
) -> Result<Json<ImportOutcome>, ApiError> {
    Ok(Json(
        state
            .db
            .profile_compare_hash(&payload.name, &payload.hash)
            .await
            .map_err(log_err!("Profiles", "Failed to compare hashes"))?,
    ))
}

pub async fn delete_profile(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Delete Profile '{}'", name),
    });

    let deleted = state.db.delete_profile(&name).await.map_err(log_err!("Profiles", "Failed to delete profile"))?;

    if deleted == 0 {
        return Err(ApiError::NotFound);
    }

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Profile '{}' deleted", name),
    });

    Ok(Json(json!(ApiResponse {
        data: name
    })))
}

pub async fn list_profiles(State(state): State<Arc<AppState>>) -> Result<Json<ApiProfilesResponse>, ApiError> {
    let profiles = state.db.list_profiles().await.map_err(log_err!("Profiles", "Failed to fetch profiles"))?;

    let len = profiles.len();

    let response: Vec<ProfilesResponse> =
        profiles.into_iter().map(ProfilesResponse::try_from).collect::<Result<Vec<ProfilesResponse>, ApiError>>()?;

    Ok(Json(ApiProfilesResponse {
        len: len.try_into().unwrap(),
        profiles: response,
    }))
}

pub async fn check_profile(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> Result<Json<DBProfile>, ApiError> {
    let modul = state.db.get_profile(&name).await.map_err(log_err!("Profiles", "Failed to fetch profile"))?;

    match modul {
        Some(h) => Ok(Json(h)),
        None => Err(ApiError::NotFound),
    }
}

pub async fn profile_add_option(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
    Json(payload): Json<serde_json::Value>,
) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Add Option to Profile '{}'", name),
    });

    state
        .db
        .profile_add_option(&name, payload)
        .await
        .map_err(log_err!("Profiles", "Failed to add Option to profile"))?;

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Added Option to Profile '{}'", name),
    });

    Ok(Json(json!(ApiResponse {
        data: name
    })))
}

pub async fn profile_remove_option(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
    Json(payload): Json<serde_json::Value>,
) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Remove Option from Profile '{}'", name),
    });

    state
        .db
        .profile_remove_option(&name, payload)
        .await
        .map_err(log_err!("Profiles", "Failed to remove Option from profile"))?;

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Removed Option from Profile '{}'", name),
    });

    Ok(Json(json!(ApiResponse {
        data: name
    })))
}

pub async fn get_profile_source(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let source = ProfilesResponse::try_from(
        state
            .db
            .get_profile(&name)
            .await
            .map_err(log_err!("Profiles", "Failed to get source"))?
            .ok_or(ApiError::NotFound)?,
    )?;

    Ok(Json(json!({
        "source": source.options,
        "hash": source.hash,
    })))
}

pub async fn put_profile_source(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
    Json(payload): Json<ProfilesRequest>,
) -> Result<Json<Value>, ApiError> {
    let source = state
        .db
        .get_profile(&name)
        .await
        .map_err(log_err!("Profiles", "Failed to get source"))?
        .ok_or(ApiError::NotFound)?;

    let edited_config = payload
        .source
        .into_nix()
        .map_err(|err| ApiError::Unprocessable(err.to_string()))?
        .ok_or_else(|| ApiError::Unprocessable("Das Profile ist leer.".into()))?;

    let edited_profile = CreateProfile {
        name: source.name,
        dir: source.dir,
        options: vec![serde_json::json!(edited_config)],
    };

    let hash = state
        .db
        .save_profile_hash(source.id, payload.hash.as_deref(), &edited_profile)
        .await
        .map_err(log_err!("Profiles", "Faiiled to save profile"))?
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
    async fn test_api_profiles_crud() {
        let state = test_state().await;

        let app_state = State(state.clone());

        let payload = Json(xanterella_core::prolyxena::CreateProfile {
            name: "api-profile".to_string(),
            dir: "server".to_string(),
            options: vec![],
        });

        let res_create = create_profile(app_state.clone(), payload).await;

        assert!(res_create.is_ok());

        let list = list_profiles(app_state.clone()).await.unwrap();

        assert_eq!(list.len, 1);

        assert_eq!(list.profiles[0].name, "api-profile");

        let check = check_profile(app_state.clone(), Path("api-profile".to_string())).await.unwrap();

        assert_eq!(check.name, "api-profile");

        let _ = profile_add_option(
            app_state.clone(),
            Path("api-profile".to_string()),
            Json(json!({"enable": {"Bool": true}})),
        )
        .await;

        let check_opt = check_profile(app_state.clone(), Path("api-profile".to_string())).await.unwrap();

        assert_eq!(check_opt.options.0.len(), 1);

        let _ = profile_remove_option(
            app_state.clone(),
            Path("api-profile".to_string()),
            Json(json!({"enable": {"Bool": true}})),
        )
        .await;

        let check_opt_rm = check_profile(app_state.clone(), Path("api-profile".to_string())).await.unwrap();

        assert!(check_opt_rm.options.0.is_empty());

        let res_del = delete_profile(app_state.clone(), Path("api-profile".to_string())).await;

        assert!(res_del.is_ok());
    }
}
