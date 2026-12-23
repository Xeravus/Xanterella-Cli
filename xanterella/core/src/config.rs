use std::{
    env,
    fs::{create_dir_all, read_to_string, write},
    path::PathBuf,
};

use serde::{Deserialize, Serialize};

use crate::{
    EventsFailed, Xanterella,
    git::GitServer,
    xanterella::{CommandRunner, Device},
};

#[derive(PartialEq, Debug, Clone)]

pub struct AppPaths {
    pub config_file: PathBuf,
    pub template_dir: Option<PathBuf>,
    pub database_url: String,
}

impl AppPaths {
    pub fn init(device_type: &Device) -> Self {
        let config_file = env::var("XANTERELLA_CONFIG").map(PathBuf::from).unwrap_or_else(|_| {
            let home = env::var("HOME").expect("Init-Fehler: HOME-Env-Variable nicht gesetzt. HOME Var wird genutzt, da XANTERELLA_CONFIG nicht gesetzt wurde");
            let path = PathBuf::from(home).join(".config/xanterella/config.toml");
            if let Some(parent) = path.parent() {
                create_dir_all(parent).ok();
            }
            path
        });

        let template_dir = match device_type {
            Device::Server => Some(config_file.with_file_name("templates")),
            Device::Cli => None,
        };

        let db_path = env::var("XANTERELLA_DB").map(PathBuf::from).unwrap_or_else(|_| {
            let home = env::var("HOME").expect("Init-Fheler: HOME-Env-Variable nicht gesetzt. HOME Var wird genutzt, da XANTERELLA_DB nicht gesetzt wurde");
            let path = PathBuf::from(home).join(".local/share/xanterella/xanterella.db");
            if let Some(parent) = path.parent() {
                create_dir_all(parent).ok();
            }
            path
        });

        let database_url = format!("sqlite://{}?mode=rwc", db_path.display());

        Self {
            config_file,
            template_dir,
            database_url,
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]

pub struct AppConfig {
    pub ip: String,
    pub port: u64,
    pub server_ip: String,
    pub config_directory: String,
    pub import_directory: String,
    pub repo_url: String,
    pub repo_main_branch: String,
    pub git_token_path: String,
    pub git_provider: GitServer,
}

impl Default for AppConfig {
    fn default() -> Self {
        AppConfig {
            config_directory: "/etc/nixos".to_string(),
            import_directory: "/etc/nixos".to_string(),
            ip: "0.0.0.0".to_string(),
            port: 3000,
            server_ip: "127.0.0.1".to_string(),
            repo_url: "".to_string(),
            repo_main_branch: "main".to_string(),
            git_token_path: "/run/secrets/gh_token_path".to_string(),
            git_provider: GitServer::default(),
        }
    }
}

impl AppConfig {
    pub fn load(path: &AppPaths) -> Self {
        if let Ok(content) = read_to_string(path.config_file.clone()) {
            match toml::from_str(&content) {
                Ok(c) => c,
                Err(e) => {
                    eprintln!(
                        "Config-Fehler: Config-server.toml enthält nicht korrektes toml. \n{} \nFallback auf Standartwerte",
                        e
                    );

                    let old_config = format!("{}.old", path.config_file.display());

                    let _ = write(old_config, content);

                    let _ = Self::default().save(path);

                    eprintln!(
                        "Config-Fehler: Ursprüngliche Config.toml wird zu 'config.toml.old' und neue Config.toml mit Standartwerte wird erstellt."
                    );

                    Self::default()
                }
            }
        } else {
            eprintln!("Config-Fehler: Config.toml existiert nicht. Fallback auf Standartwerte");

            let default_config = Self::default();

            let _ = default_config.save(path);

            default_config
        }
    }

    pub fn save(&self, path: &AppPaths) -> Result<(), std::io::Error> {
        let content = toml::to_string(self).expect("Config-Fehler: Content konnte nicht in toml umgewandelt werden");

        write(path.config_file.clone(), content)
    }
}

impl<C: CommandRunner> Xanterella<C> {
    pub fn load_config(&self) -> AppConfig {
        AppConfig::load(&self.paths)
    }

    pub fn save_config(&self, content: AppConfig) -> Result<(), EventsFailed> {
        let paths = content;

        paths.save(&self.paths).map_err(|err| EventsFailed::ConfigSave(err.to_string()))?;

        Ok(())
    }

    pub fn get_server_url(&self) -> String {
        let config = self.load_config();

        format!("{}:{}", config.server_ip, config.port)
    }
}

#[derive(Serialize, Deserialize)]

pub struct AppSettings {
    pub nixchecking: NixChecking,
}

#[derive(Serialize, Deserialize)]

pub struct AppSettingsGet {
    pub setting: SettingKey,
}

#[derive(Serialize, Deserialize)]

pub struct AppSettingsChange {
    pub setting: SettingValue,
}

#[derive(Serialize, Deserialize, strum::EnumDiscriminants)]
#[serde(rename_all = "kebab-case")]
#[strum_discriminants(name(SettingKey))]
#[strum_discriminants(derive(Serialize, Deserialize))]
#[strum_discriminants(serde(rename_all = "kebab-case"))]

pub enum SettingValue {
    FlakeCheck(NixChecking),
    GitProvider(GitServer),
}

#[derive(Serialize, Deserialize, Clone)]

pub enum NixChecking {
    True,
    False,
    PauseFor(u8),
}

impl AppSettings {
    #[allow(clippy::should_implement_trait)]

    pub fn default() -> Self {
        AppSettings {
            nixchecking: NixChecking::True,
        }
    }
}
