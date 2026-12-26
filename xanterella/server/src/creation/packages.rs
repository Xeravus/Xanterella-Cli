use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
};
use prolyxena::engine::{core::NixValue, generator::generate::IntoNixValue};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use xanterella_core::{
    database::db::DBPackage,
    hashing::ImportOutcome,
    prolyxena::{CompareHash, CreatePackage},
    xanterella::{EventFormat, EventState},
};

use crate::{ApiError, ApiResponse, AppState, NixValuesExtract, log_err};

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

impl TryFrom<DBPackage> for PackagesResponse {
    type Error = ApiError;

    fn try_from(db_package: DBPackage) -> Result<Self, Self::Error> {
        Ok(Self {
            id: db_package.id,
            name: db_package.name,
            url: db_package.url,
            flake: db_package.flake,
            hash: db_package.hash,
            follows: db_package
                .follows
                .0
                .format_nix_values()
                .map_err(|err| ApiError::Unprocessable(err.to_string()))?,
        })
    }
}

#[derive(Deserialize)]
pub struct PackagesRequest {
    pub source: String,
    pub hash: Option<String>,
}

pub async fn create_package(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreatePackage>,
) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Add Package '{}'", payload.name),
    });

    state.db.add_package(&payload).await.map_err(log_err!("Packages", "Failed to add package"))?;

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Package '{}' added", payload.name),
    });

    Ok(Json(json!(ApiResponse {
        data: payload.name
    })))
}

pub async fn update_package(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CreatePackage>,
) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Update Package '{}'", payload.name),
    });

    state.db.import_package(&payload).await.map_err(log_err!("Packages", "Failed to update package"))?;

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Package '{}' updated", payload.name),
    });

    Ok(Json(json!(ApiResponse {
        data: payload.name
    })))
}

pub async fn compare_package_hash(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<CompareHash>,
) -> Result<Json<ImportOutcome>, ApiError> {
    Ok(Json(
        state
            .db
            .package_compare_hash(&payload.name, &payload.hash)
            .await
            .map_err(log_err!("Packages", "Failed to compare hashes"))?,
    ))
}

pub async fn delete_package(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let _ = state.tx.send(EventFormat {
        state: EventState::Run,
        step: format!("Delte Package '{}'", name),
    });

    let deleted = state.db.delete_package(&name).await.map_err(log_err!("Packages", "Failed to delete package"))?;

    if deleted == 0 {
        return Err(ApiError::NotFound);
    }

    let _ = state.tx.send(EventFormat {
        state: EventState::Finish,
        step: format!("Package '{}' deleted", name),
    });

    Ok(Json(json!(ApiResponse {
        data: name
    })))
}

pub async fn list_packages(State(state): State<Arc<AppState>>) -> Result<Json<ApiPackagesResponse>, ApiError> {
    let packages = state.db.list_packages().await.map_err(log_err!("Packages", "Failed to fetch packages"))?;

    let len = packages.len();

    let response: Vec<PackagesResponse> =
        packages.into_iter().map(PackagesResponse::try_from).collect::<Result<Vec<PackagesResponse>, ApiError>>()?;

    Ok(Json(ApiPackagesResponse {
        len: len.try_into().unwrap(),
        packages: response,
    }))
}

pub async fn check_package(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> Result<Json<DBPackage>, ApiError> {
    let package = state.db.get_package(&name).await.map_err(log_err!("Packages", "Failed to fetch package"))?;

    match package {
        Some(t) => Ok(Json(t)),
        None => Err(ApiError::NotFound),
    }
}

pub async fn get_package_source(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let source = PackagesResponse::try_from(
        state
            .db
            .get_package(&name)
            .await
            .map_err(log_err!("Packages", "Failed to get source"))?
            .ok_or(ApiError::NotFound)?,
    )?;

    Ok(Json(json!({
        "source": source.follows,
        "hash": source.hash,
    })))
}

pub async fn put_package_source(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
    Json(payload): Json<PackagesRequest>,
) -> Result<Json<Value>, ApiError> {
    let source = state
        .db
        .get_package(&name)
        .await
        .map_err(log_err!("Packages", "Failed to get source"))?
        .ok_or(ApiError::NotFound)?;

    let edited_config = payload
        .source
        .into_nix()
        .map_err(|err| ApiError::Unprocessable(err.to_string()))?
        .ok_or_else(|| ApiError::Unprocessable("Das Package ist leer.".into()))?;

    if !matches!(edited_config, NixValue::AttrSet(_)) {
        return Err(ApiError::Unprocessable("Follows muss ein Nix-Attributset sein.".into()));
    }

    let edited_package = CreatePackage {
        name: source.name,
        url: source.url,
        flake: source.flake,
        follows: vec![serde_json::json!(edited_config)],
    };

    let hash = state
        .db
        .save_package_hash(source.id, payload.hash.as_deref(), &edited_package)
        .await
        .map_err(log_err!("Packages", "Failed to save package"))?
        .ok_or(ApiError::Conflict)?;

    Ok(Json(json!({
        "status": "success",
        "hash": hash,
    })))
}
