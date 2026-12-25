pub mod app;
pub mod config;
pub mod creation;
pub mod deploy;
pub mod generate;
pub mod logging;
pub mod settings;
pub mod test_helper;

use std::sync::Arc;

use axum::{Json, http::StatusCode, response::IntoResponse};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::sync::{Mutex, RwLock, broadcast};
use xanterella_core::{
    Xanterella,
    config::{AppConfig, AppSettings, NixChecking},
    database::db::Database,
    generate::NixValuesExtract,
    xanterella::{Device, EventFormat, RealCommandRunner},
};

use crate::app::*;

pub struct AppState {
    pub xanterella: Xanterella<RealCommandRunner>,
    pub tx: broadcast::Sender<EventFormat>,
    pub db: Database,
    pub config: RwLock<AppConfig>,
    pub lock: Arc<Mutex<()>>,
    pub settings: RwLock<AppSettings>,
}

#[allow(unused)]
#[derive(Debug)]
pub enum ApiError {
    NotFound,
    InvalidInput(String),
    InternalError,
    Conflict,
    Unprocessable(String),
}

impl IntoResponse for ApiError {
    fn into_response(self) -> axum::response::Response {
        let (status, error_msg) = match self {
            ApiError::NotFound => (StatusCode::NOT_FOUND, "Data not found".to_string()),
            ApiError::InvalidInput(err) => (StatusCode::BAD_REQUEST, err),
            ApiError::InternalError => (StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error".to_string()),
            ApiError::Conflict => (StatusCode::CONFLICT, "Conflict".to_string()),
            ApiError::Unprocessable(err) => (StatusCode::UNPROCESSABLE_ENTITY, format!("Unprocessable Input: {}", err)),
        };

        let body = Json(json!({
            "error": error_msg,
        }));

        (status, body).into_response()
    }
}

#[derive(Serialize, Deserialize)]
pub struct ApiResponse<T> {
    pub data: T,
}

#[derive(Serialize, Deserialize)]
pub enum ApiResponseStatus {
    Success,
}

#[tokio::main]
async fn main() {
    let (tx, _rx) = broadcast::channel::<EventFormat>(100);

    let (mut xanterella, config) = Xanterella::init(RealCommandRunner, Device::Server);

    xanterella.set_sender(tx.clone());

    let db = Database::init(&xanterella.paths.database_url)
        .await
        .expect("Init-Fehler: Datenkbank konnte nicht initialisiert werden");

    #[cfg(feature = "dev")]
    {
        xanterella.get_templates().expect("Templates beim Serverstart prüfen");
    }

    let state = Arc::new(AppState {
        xanterella,
        tx,
        db,
        config: RwLock::new(config.clone()),
        lock: Arc::new(Mutex::new(())),
        settings: RwLock::new(AppSettings::default()),
    });

    let app = create_app(state);

    let ip = format!("{}:{}", config.ip, config.port);

    let listener = tokio::net::TcpListener::bind(&ip).await.expect("Failed to bind Tcp Listener");

    println!("Server running on http://{}", ip);

    let _ = axum::serve(listener, app).await.map_err(log_err!("Failed to start Server"));
}

#[cfg(test)]
#[path = "../tests/support/router.rs"]
mod router_integration;
