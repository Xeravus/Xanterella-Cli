pub mod commands;
pub mod execute;
pub mod generation;
pub mod server;
use xanterella_core::config::AppConfig;

pub(crate) fn get_url(url: Option<&str>, config: &AppConfig) -> String {
    url.map(str::to_owned).unwrap_or_else(|| format!("{}:{}", config.server_ip, config.port))
}

pub(crate) fn get_flake(flake: Option<&str>, config: &AppConfig) -> String {
    flake.unwrap_or(&config.import_directory).to_owned()
}

pub(crate) fn return_err(err: reqwest::Error) {
    eprintln!("Error while sending Request: {}", err);
}
