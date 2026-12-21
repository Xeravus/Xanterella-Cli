use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
};
use serde::Serialize;
use serde_json::{Value, json};
use xanterella_core::{
    database::db::DBProfile,
    hashing::ImportOutcome,
    prolyxena::{CompareHash, CreateProfile},
    xanterella::{EventFormat, EventState},
};

use crate::{ApiError, AppState, NixValuesExtract};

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

impl From<DBProfile> for ProfilesResponse {
    fn from(db_profile: DBProfile) -> Self {
        Self {
            id: db_profile.id,
            name: db_profile.name,
            dir: db_profile.dir,
            options: db_profile.options.0.format_nix_values(),
            hash: db_profile.hash,
        }
    }
}

pub async fn create_profile(
    State(state): State<Arc<AppState>>, Json(payload): Json<CreateProfile>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Add Profile '{}'", payload.name),
    });
    state.db.add_profile(&payload).await.map_err(|_| ApiError::InternalError)?;

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Profile '{}' added", payload.name),
    });

    Ok(Json(json!({
        "status": "success",
        "profilename": payload.name
    })))
}

pub async fn update_profile(
    State(state): State<Arc<AppState>>, Json(payload): Json<CreateProfile>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Update Profile '{}'", payload.name),
    });

    state.db.import_profile(&payload).await.map_err(|_| ApiError::InternalError)?;

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Profile '{}' updated", payload.name),
    });
    Ok(Json(json!({
        "status": "success",
        "profilename": payload.name,
    })))
}

pub async fn compare_profile_hash(
    State(state): State<Arc<AppState>>, Json(payload): Json<CompareHash>,
) -> Result<Json<ImportOutcome>, ApiError> {
    Ok(Json(state.db.profile_compare_hash(&payload.name, &payload.hash).await.map_err(|_| ApiError::InternalError)?))
}

pub async fn delete_profile(
    State(state): State<Arc<AppState>>, Path(name): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Delete Profile '{}'", name),
    });
    let deleted = state.db.delete_profile(&name).await.map_err(|_| ApiError::InternalError)?;

    if deleted == 0 {
        return Err(ApiError::NotFound);
    }

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Profile '{}' deleted", name),
    });
    Ok(Json(json!({
        "status": "success",
        "profilename": name
    })))
}

pub async fn list_profiles(State(state): State<Arc<AppState>>) -> Result<Json<ApiProfilesResponse>, ApiError> {
    let profiles = state.db.list_profiles().await.map_err(|_| ApiError::InternalError)?;
    let len = profiles.len();
    let response: Vec<ProfilesResponse> = profiles.into_iter().map(ProfilesResponse::from).collect();
    Ok(Json(ApiProfilesResponse {
        len: len.try_into().unwrap(),
        profiles: response,
    }))
}

pub async fn check_profile(
    State(state): State<Arc<AppState>>, Path(name): Path<String>,
) -> Result<Json<DBProfile>, ApiError> {
    let modul = state.db.get_profile(&name).await.map_err(|_| ApiError::InternalError)?;
    match modul {
        Some(h) => Ok(Json(h)),
        None => Err(ApiError::NotFound),
    }
}

pub async fn profile_add_option(
    State(state): State<Arc<AppState>>, Path(name): Path<String>, Json(payload): Json<serde_json::Value>,
) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Add Option to Profile '{}'", name),
    });
    state.db.profile_add_option(&name, payload).await.map_err(|_| ApiError::InternalError)?;
    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Added Option to Profile '{}'", name),
    });
    Ok(Json(json!({
        "status": "success",
        "profile": name,
    })))
}

pub async fn profile_remove_option(
    State(state): State<Arc<AppState>>, Path(name): Path<String>, Json(payload): Json<serde_json::Value>,
) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Remove Option from Profile '{}'", name),
    });
    state.db.profile_remove_option(&name, payload).await.map_err(|_| ApiError::InternalError)?;
    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Removed Option from Profile '{}'", name),
    });
    Ok(Json(json!({
        "status": "success",
        "profile": name,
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

        let _ =
            profile_add_option(app_state.clone(), Path("api-profile".to_string()), Json(json!({"enable": true}))).await;
        let check_opt = check_profile(app_state.clone(), Path("api-profile".to_string())).await.unwrap();
        assert_eq!(check_opt.options.0.len(), 1);

        let _ =
            profile_remove_option(app_state.clone(), Path("api-profile".to_string()), Json(json!({"enable": true})))
                .await;
        let check_opt_rm = check_profile(app_state.clone(), Path("api-profile".to_string())).await.unwrap();
        assert!(check_opt_rm.options.0.is_empty());

        let res_del = delete_profile(app_state.clone(), Path("api-profile".to_string())).await;
        assert!(res_del.is_ok());
    }
}
