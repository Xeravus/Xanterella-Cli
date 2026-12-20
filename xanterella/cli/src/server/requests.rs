use reqwest::Client;
use serde_json::json;
use xanterella_core::{
    Xanterella,
    xanterella::{Device, RealCommandRunner},
};

use crate::{get_url, return_err};

#[allow(clippy::result_unit_err)]
pub async fn request_clear(url: Option<&str>) -> Result<(), ()> {
    let (_app, config) = Xanterella::init(RealCommandRunner, Device::Cli);
    let client = Client::new();
    let response = client
        .get(format!("http://{}/clear", get_url(url, &config)))
        .send()
        .await
        .map_err(return_err)?
        .error_for_status()
        .map_err(return_err)?;
    if response.status().is_success() {
        println!("DB geleert");
        Ok(())
    } else {
        eprintln!("Request-Fehler: Konnte DB nicht leeren: {}", response.status());
        Err(())
    }
}

#[allow(clippy::result_unit_err)]
pub async fn request_generate(url: Option<&str>) -> Result<(), ()> {
    let (_app, config) = Xanterella::init(RealCommandRunner, Device::Cli);
    let client = Client::new();
    let response = client
        .get(format!("http://{}/generate", get_url(url, &config)))
        .send()
        .await
        .map_err(return_err)?
        .error_for_status()
        .map_err(return_err)?;
    if response.status().is_success() {
        println!("Config-Generation gestartet");
        Ok(())
    } else {
        eprintln!("Request-Fehler: Konnte die Config nicht generieren: {}", response.status());
        Err(())
    }
}

#[allow(clippy::result_unit_err)]
pub async fn request_wipe(url: Option<&str>) -> Result<(), ()> {
    let (_app, config) = Xanterella::init(RealCommandRunner, Device::Cli);
    let client = Client::new();
    let response = client
        .get(format!("http://{}/wipe", get_url(url, &config)))
        .send()
        .await
        .map_err(return_err)?
        .error_for_status()
        .map_err(return_err)?;
    if response.status().is_success() {
        println!("Config gelöscht");
        Ok(())
    } else {
        eprintln!("Request-Fehler: Konnte den Config Ordner nicht löschen: {}", response.status());
        Err(())
    }
}

#[allow(clippy::result_unit_err)]
pub async fn request_check(url: Option<&str>) -> Result<(), ()> {
    let (_app, config) = Xanterella::init(RealCommandRunner, Device::Cli);
    let client = Client::new();
    let response = client
        .get(format!("http://{}/config/check", get_url(url, &config)))
        .send()
        .await
        .map_err(return_err)?
        .error_for_status()
        .map_err(return_err)?;
    if response.status().is_success() {
        println!("Config gecheckt");
        Ok(())
    } else {
        eprintln!("Request-Fehler: Config ist nicht valide: {}", response.status());
        Err(())
    }
}

#[allow(clippy::result_unit_err)]
pub async fn request_deployment<T: AsRef<str>>(url: Option<&str>, hosts: &[T]) -> Result<(), ()> {
    let (_app, config) = Xanterella::init(RealCommandRunner, Device::Cli);
    let client = Client::new();
    let base_url = format!("http://{}/deploy", get_url(url, &config));
    let response = if hosts.is_empty() {
        println!("Sende Deployment für alle Hosts");
        client.get(base_url).send().await.map_err(return_err)?
    } else {
        let hosts_vec: Vec<&str> = hosts.iter().map(|s| s.as_ref()).collect();
        println!("Sende Deployment für Hosts: {:?}", hosts_vec);
        let payload = json!({
            "hosts": hosts_vec
        });

        client.post(base_url).json(&payload).send().await.map_err(return_err)?
    };

    if response.status().is_success() {
        println!("Deployment gestartet");
        Ok(())
    } else {
        eprintln!("Request-Fehler: Deployment konnte nicht gestartet werden: {}", response.status());
        Err(())
    }
}
