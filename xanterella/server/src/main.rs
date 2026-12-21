pub mod app;
pub mod config;
pub mod creation;
pub mod deploy;
pub mod generate;
pub mod settings;
pub mod test_helper;
use std::sync::Arc;

use axum::{Json, http::StatusCode, response::IntoResponse};
use indexmap::IndexMap;
use prolyxena::engine::{core::NixValue, formater::core::Format};
use serde_json::json;
use tokio::sync::{Mutex, RwLock, broadcast};
use xanterella_core::{
    Xanterella,
    config::{AppConfig, AppSettings, NixChecking},
    database::db::Database,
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
}

impl IntoResponse for ApiError {
    fn into_response(self) -> axum::response::Response {
        let (status, error_msg) = match self {
            ApiError::NotFound => (StatusCode::NOT_FOUND, "Data not found".to_string()),
            ApiError::InvalidInput(err) => (StatusCode::BAD_REQUEST, err),
            ApiError::InternalError => (StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error".to_string()),
            ApiError::Conflict => (StatusCode::CONFLICT, "Conflict".to_string()),
        };

        let body = Json(json!({
            "error": error_msg,
        }));
        (status, body).into_response()
    }
}

pub(crate) trait NixValuesExtract {
    fn format_nix_values(&self) -> String;
}

impl NixValuesExtract for [serde_json::Value] {
    fn format_nix_values(&self) -> String {
        self.iter()
            .map(|val| {
                if let Ok(nix_ast) = serde_json::from_value::<NixValue>(val.clone()) {
                    return nix_ast.format_nix(0);
                }
                if let Ok(map) = serde_json::from_value::<IndexMap<String, NixValue>>(val.clone()) {
                    return NixValue::AttrSet(map).format_nix(0);
                }
                format!("Deserialisierungs-Fehler beim Lesen. \n Ursprüngliches JSON: {}", val)
            })
            .collect::<Vec<String>>()
            .join("\n")
    }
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

    axum::serve(listener, app).await.expect("Failed to start Server");
}

#[cfg(test)]
#[path = "../tests/support/router.rs"]
mod router_integration;
