pub mod commands;
pub mod execute;
pub mod generation;
pub mod server;

use xanterella_core::{Xanterella, config::AppPaths, xanterella::RealCommandRunner};

pub(crate) async fn get_url(url: Option<&str>) -> String {
    if let Some(token) = url {
        token.to_owned()
    } else {
        let path = AppPaths::init();
        let mut xanterella = Xanterella::new(RealCommandRunner);
        xanterella.set_config(path);
        let config = xanterella.load_config();
        format!("{}:{}", config.server_ip, config.port)
    }
}

pub(crate) async fn get_flake(flake: Option<&str>) -> String {
    if let Some(dir) = flake {
        dir.to_owned()
    } else {
        let path = AppPaths::init();
        let mut xanterella = Xanterella::new(RealCommandRunner);
        xanterella.set_config(path);
        let config = xanterella.load_config();
        config.import_directory
    }
}

pub(crate) fn return_err(err: reqwest::Error) {
    eprintln!("Error while sending Request: {}", err);
}
