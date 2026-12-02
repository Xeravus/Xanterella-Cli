pub mod commands;
pub mod execute;
pub mod server;

use xanterella_core::xanterella::RealCommandRunner;
use xanterella_core::Xanterella;
use xanterella_core::config::AppPaths;


pub(crate) async fn get_url(url: Option<&str>) -> String {
    if let Some(token) = url {
        return token.to_owned();
    } else {
        let path = AppPaths::init();
        let mut xanterella = Xanterella::new(RealCommandRunner);
        xanterella.set_config(path);
        let config = xanterella.load_config();
        return format!("{}:{}", config.server_ip, config.port);
    }
}

pub(crate) async fn get_flake(flake: Option<&str>) -> String {
    if let Some(dir) = flake {
        return dir.to_owned();
    } else {
        let path  = AppPaths::init();
        let mut xanterella = Xanterella::new(RealCommandRunner);
        xanterella.set_config(path);
        let config = xanterella.load_config();
        return config.import_directory
    }
}
