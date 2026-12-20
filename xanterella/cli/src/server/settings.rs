use reqwest::Client;
use xanterella_core::{
    Xanterella,
    config::{AppSettingsChange, AppSettingsGet, NixChecking, SettingKey, SettingValue},
    xanterella::{Device, RealCommandRunner},
};

use crate::{get_url, return_err};

#[allow(clippy::result_unit_err)]
pub async fn get_setting(url: Option<&str>, setting: SettingKey) -> Result<(), ()> {
    let (_app, config) = Xanterella::init(RealCommandRunner, Device::Cli);
    let client = Client::new();
    let base_url = format!("http://{}/settings", get_url(url, &config));
    let response = client
        .get(base_url)
        .query(&AppSettingsGet {
            setting,
        })
        .send()
        .await
        .map_err(return_err)?
        .error_for_status()
        .map_err(return_err)?;
    let response = response.error_for_status().map_err(return_err)?;
    let value = response.json::<SettingValue>().await.map_err(return_err)?;

    match value {
        SettingValue::FlakeCheck(NixChecking::True) => println!("Flake-Check active"),
        SettingValue::FlakeCheck(NixChecking::False) => println!("Flake-Check deactive"),
        SettingValue::FlakeCheck(NixChecking::PauseFor(runs)) => println!("Flake-Check paused for {}", runs),
        SettingValue::GitProvider(server) => println!("Git-Server: {:#?}", server),
    }
    Ok(())
}

#[allow(clippy::result_unit_err)]
pub async fn change_setting(url: Option<&str>, setting: SettingValue) -> Result<(), ()> {
    let (_app, config) = Xanterella::init(RealCommandRunner, Device::Cli);
    let client = Client::new();
    let base_url = format!("http://{}/settings", get_url(url, &config));
    client
        .post(base_url)
        .json(&AppSettingsChange {
            setting,
        })
        .send()
        .await
        .map_err(return_err)?
        .error_for_status()
        .map_err(return_err)?;

    println!("Setting Changed");

    Ok(())
}
