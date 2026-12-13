#[cfg(test)]
pub mod tests_utils {
    use std::{path::PathBuf, sync::Arc};

    use tokio::sync::broadcast;
    use xanterella_core::{
        config::{AppConfig, AppPaths, AppSettings},
        database::db::Database,
    };

    use crate::AppState;

    pub async fn test_state() -> Arc<AppState> {
        let (tx, _rx) = broadcast::channel(100);
        let db = Database::init("sqlite::memory:").await.unwrap();
        let config = AppConfig {
            config_directory: String::new(),
            ip: String::new(),
            port: 0,
            repo_url: String::new(),
            repo_main_branch: String::new(),
            ..AppConfig::default()
        };
        let paths = AppPaths {
            config_file: PathBuf::new(),
            database_url: String::new(),
        };
        Arc::new(AppState {
            lock: Default::default(),
            settings: tokio::sync::RwLock::new(AppSettings::default()),
            tx,
            db,
            config: config.into(),
            paths,
        })
    }
}
