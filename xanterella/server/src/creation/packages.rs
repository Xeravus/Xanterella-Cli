use crate::ApiError;
use axum::Json;
use xanterella_core::database::db::DBPackage;
use axum::extract::Path;
use crate::AppState;
use std::sync::Arc;
use axum::extract::State;
use xanterella_core::xanterella::EventState;
use xanterella_core::xanterella::EventFormat;
use serde_json::Value;
use xanterella_core::prolyxena::CreatePackage;
use serde_json::json;
use serde::Serialize;
use xanterella_core::hashing::ImportOutcome;
use xanterella_core::prolyxena::CompareHash;
use crate::NixValuesExtract;

#[derive(Serialize)]
pub struct ApiPackagesResponse {
    pub len: i64,
    pub packages: Vec<PackagesResponse>,
}

#[derive(Serialize)]
pub struct PackagesResponse {
    pub id: i64,
    pub name: String,
    pub url: String,
    pub flake: bool,
    pub hash: Option<String>,
    pub follows: String,
}

impl From<DBPackage> for PackagesResponse {
    fn from(db_package: DBPackage) -> Self {
        Self {
            id: db_package.id,
            name: db_package.name,
            url: db_package.url,
            flake: db_package.flake,
            hash: db_package.hash,
            follows: db_package.follows.0.format_nix_values(),
        }
    }
}

pub async fn create_package(State(state): State<Arc<AppState>>, Json(payload): Json<CreatePackage>) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Add Package '{}'", payload.name),
    });
    state.db.add_package(&payload).await.map_err(|_| ApiError::InternalError)?;

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Package '{}' added", payload.name),
    });
    Ok(Json(json!({
        "status": "success",
        "name": payload.name
    })))
}

pub async fn update_package(State(state): State<Arc<AppState>>, Json(payload): Json<CreatePackage>) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Update Package '{}'", payload.name),
    });
    state.db.import_package(&payload).await.map_err(|_| ApiError::InternalError)?;

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Package '{}' updated", payload.name),
    });
    Ok(Json(json!({
        "status": "success",
        "name": payload.name
    })))
}

pub async fn compare_package_hash(
    State(state): State<Arc<AppState>>, Json(payload): Json<CompareHash>,
) -> Result<Json<ImportOutcome>, ApiError> {
    Ok(Json(state.db.package_compare_hash(&payload.name, &payload.hash).await.map_err(|_| ApiError::InternalError)?))
}

pub async fn delete_package(State(state): State<Arc<AppState>>, Path(name): Path<String>) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Delte Package '{}'", name),
    });
    let deleted = state.db.delete_package(&name).await.map_err(|_| ApiError::InternalError)?;

    if deleted == 0 {
        return Err(ApiError::NotFound);
    }

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Package '{}' deleted", name),
    });
    Ok(Json(json!({
        "status": "success",
        "name": name,
    })))
}

pub async fn list_packages(State(state): State<Arc<AppState>>) -> Result<Json<ApiPackagesResponse>, ApiError> {
    let packages = state.db.list_packages().await.map_err(|_| ApiError::InternalError)?;
    let len = packages.len();
    let response: Vec<PackagesResponse> = packages.into_iter().map(PackagesResponse::from).collect();
    Ok(Json(ApiPackagesResponse {
        len: len.try_into().unwrap(),
        packages: response,
    }))
}

pub async fn check_package(
    State(state): State<Arc<AppState>>, Path(name): Path<String>,
) -> Result<Json<DBPackage>, ApiError> {
    let package = state.db.get_package(&name).await.map_err(|_| ApiError::InternalError)?;
    match package {
        Some(t) => Ok(Json(t)),
        None => Err(ApiError::NotFound),
    }
}
