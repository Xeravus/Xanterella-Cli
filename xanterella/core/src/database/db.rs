use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{
    FromRow,
    sqlite::{SqlitePool, SqlitePoolOptions},
    types::Json,
};
use thiserror::Error;

use crate::hashing::ImportOutcome;

#[derive(Debug, Error)]

pub enum DBError {
    #[error("Ungültiges Nix: {0}")]
    Invalid(String),

    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, sqlx::Type)]
#[sqlx(rename_all = "lowercase")]

pub enum GenerationStatus {
    Started,
    Failed,
    Unchanged,
    Finished,
}

impl GenerationStatus {
    #[allow(clippy::inherent_to_string)]

    pub fn to_string(self) -> String {
        match self {
            GenerationStatus::Started => String::from("Started"),
            GenerationStatus::Failed => String::from("Failed"),
            GenerationStatus::Unchanged => String::from("Unchanged"),
            GenerationStatus::Finished => String::from("Finished"),
        }
    }

    pub fn to_str(&self) -> &str {
        match self {
            GenerationStatus::Started => "Started",
            GenerationStatus::Failed => "Failed",
            GenerationStatus::Unchanged => "Unchanged",
            GenerationStatus::Finished => "Finished",
        }
    }
}

#[derive(Debug, Clone)]

pub struct Database {
    pub pool: SqlitePool,
}

#[derive(Serialize, Deserialize, FromRow, Debug, Clone)]

pub struct DBHost {
    pub id: i64,
    pub hostname: String,
    pub ip: String,
    pub system: String,
    pub remote_deploy: bool,
    pub profiles: Json<Vec<Value>>,
    pub hardware: Json<Vec<Value>>,
    pub options: Json<Vec<Value>>,
    pub config: Json<Vec<Value>>,
    pub imports: Json<Vec<Value>>,
    pub hash: Option<String>,
}

#[derive(Serialize, Deserialize, FromRow, Debug, Clone)]

pub struct DBProfile {
    pub id: i64,
    pub name: String,
    pub dir: String,
    pub options: Json<Vec<Value>>,
    pub hash: Option<String>,
}

#[derive(Serialize, Deserialize, FromRow, Debug, Clone)]

pub struct DBModul {
    pub id: i64,
    pub name: String,
    pub desc: String,
    pub category: String,
    pub options: Json<Vec<Value>>,
    pub config: Json<Vec<Value>>,
    pub hash: Option<String>,
}

#[derive(Serialize, Deserialize, FromRow, Debug, Clone)]

pub struct DBTemplate {
    pub id: i64,
    pub name: String,
    pub path: String,
    pub config: Json<Vec<Value>>,
    pub hash: Option<String>,
}

#[derive(Serialize, Deserialize, FromRow, Debug, Clone)]

pub struct DBRaw {
    pub id: i64,
    pub name: String,
    pub path: String,
    pub content: Vec<u8>,
    pub readable: bool,
    pub hash: Option<String>,
}

#[derive(Serialize, Deserialize, FromRow, Debug, Clone)]

pub struct DBPackage {
    pub id: i64,
    pub name: String,
    pub url: String,
    pub flake: bool,
    pub hash: Option<String>,
    pub follows: Json<Vec<Value>>,
}

#[derive(Serialize, Deserialize, FromRow, Debug, Clone)]

pub struct DBGeneration {
    pub id: i64,
    pub date: i64,
    pub status: GenerationStatus,
}

pub trait ImportHash {
    fn stored_hash(&self) -> Option<&str>;
}

impl ImportHash for DBHost {
    fn stored_hash(&self) -> Option<&str> {
        self.hash.as_deref()
    }
}

impl ImportHash for DBProfile {
    fn stored_hash(&self) -> Option<&str> {
        self.hash.as_deref()
    }
}

impl ImportHash for DBModul {
    fn stored_hash(&self) -> Option<&str> {
        self.hash.as_deref()
    }
}

impl ImportHash for DBTemplate {
    fn stored_hash(&self) -> Option<&str> {
        self.hash.as_deref()
    }
}

impl ImportHash for DBRaw {
    fn stored_hash(&self) -> Option<&str> {
        self.hash.as_deref()
    }
}

impl ImportHash for DBPackage {
    fn stored_hash(&self) -> Option<&str> {
        self.hash.as_deref()
    }
}

pub(crate) fn compare_hash<H: ImportHash>(existing: Option<&H>, incoming: &str) -> ImportOutcome {
    match existing {
        None => ImportOutcome::Created,
        Some(entry) if entry.stored_hash() == Some(incoming) => ImportOutcome::Unchanged,
        Some(_) => ImportOutcome::Updated,
    }
}

impl Database {
    pub async fn init(db_url: &str) -> Result<Self, sqlx::Error> {
        let pool = SqlitePoolOptions::new().max_connections(5).connect(db_url).await?;

        eprintln!("Doing migrations");

        sqlx::migrate!("../migrations/").run(&pool).await?;

        eprintln!("Migrations done");

        Ok(Self {
            pool,
        })
    }

    pub async fn clear(&self) -> Result<HashMap<String, u64>, sqlx::Error> {
        let mut result = HashMap::new();

        if let Ok(hosts) = sqlx::query!("DELETE FROM hosts").execute(&self.pool).await {
            result.insert("Hosts".to_string(), hosts.rows_affected());
        }

        if let Ok(profiles) = sqlx::query!("DELETE FROM profiles").execute(&self.pool).await {
            result.insert("Profiles".to_string(), profiles.rows_affected());
        }

        if let Ok(modules) = sqlx::query!("DELETE FROM modules").execute(&self.pool).await {
            result.insert("Modules".to_string(), modules.rows_affected());
        }

        if let Ok(templates) = sqlx::query!("DELETE FROM templates").execute(&self.pool).await {
            result.insert("Templates".to_string(), templates.rows_affected());
        }

        if let Ok(raw) = sqlx::query!("DELETE FROM raw").execute(&self.pool).await {
            result.insert("Raw".to_string(), raw.rows_affected());
        }

        if let Ok(package) = sqlx::query!("DELETE FROM packages").execute(&self.pool).await {
            result.insert("Packages".to_string(), package.rows_affected());
        }

        Ok(result)
    }
}
