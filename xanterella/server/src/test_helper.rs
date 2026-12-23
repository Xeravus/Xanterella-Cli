#[cfg(test)]

pub mod tests_utils {

    use std::{path::PathBuf, sync::Arc};

    use tokio::sync::broadcast;
    use xanterella_core::{
        Xanterella,
        config::{AppConfig, AppPaths, AppSettings},
        database::db::Database,
        xanterella::{Device, RealCommandRunner},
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
            template_dir: Some("templates".into()),
            database_url: "sqlite::memory:".into(),
        };

        let mut xanterella = Xanterella::new(RealCommandRunner, Device::Server, paths);

        xanterella.set_sender(tx.clone());

        Arc::new(AppState {
            lock: Default::default(),
            settings: tokio::sync::RwLock::new(AppSettings::default()),
            tx,
            db,
            config: config.into(),
            xanterella,
        })
    }
}
