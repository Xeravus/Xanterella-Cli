use prolyxena::engine::lexer::vfs::FsData;
use reqwest::{Client, StatusCode};
use serde::Serialize;
use thiserror::Error;
use xanterella_core::{
    Xanterella,
    hashing::{ImportOutcome, content_hash},
    prolyxena::{
        CompareHash, CreateHost, CreateModul, CreatePackage, CreateProfile, CreateRaw, CreateTemplate, Nixtractor,
    },
    xanterella::{Device, RealCommandRunner},
};

use crate::{get_flake, get_url};

#[derive(Debug, Error)]

pub enum ImportError {
    #[error("Konnte kein Hash aus den Daten erstellen: {0}")]
    Serialize(#[from] serde_json::Error),

    #[error("Request-Fehler: {endpunkt} für '{name}' fehlgeschlagen: {source}")]
    Request {
        endpunkt: String,
        name: String,
        #[source]
        source: reqwest::Error,
    },

    #[error("Abgelehnt: {endpunkt} für '{name}': {status} - {body}")]
    Rejected { endpunkt: String, name: String, status: StatusCode, body: String },

    #[error("Prolyxena konnte Dateien nicht vollständig verarbeiten: {e}")]
    Prolyxena { e: String },

    #[error("Konnte die Daten nicht richtig für den Import vorbereiten: {e}")]
    Nixtractor { e: String },
}

pub(crate) enum EndpointType {
    Create,
    Update,
}

trait ApiSend: Serialize {
    const ENDPOINT: &'static str;

    fn endpoint(endpoint: &EndpointType) -> String;

    fn name(&self) -> &str;
}

impl ApiSend for CreateHost {
    const ENDPOINT: &'static str = "/hosts";

    fn endpoint(endpoint: &EndpointType) -> String {
        match endpoint {
            EndpointType::Create => format!("{}/create", Self::ENDPOINT),
            EndpointType::Update => format!("{}/update", Self::ENDPOINT),
        }
    }

    fn name(&self) -> &str {
        &self.hostname
    }
}

impl ApiSend for CreateProfile {
    const ENDPOINT: &'static str = "/profiles";

    fn endpoint(endpoint: &EndpointType) -> String {
        match endpoint {
            EndpointType::Create => format!("{}/create", Self::ENDPOINT),
            EndpointType::Update => format!("{}/update", Self::ENDPOINT),
        }
    }

    fn name(&self) -> &str {
        &self.name
    }
}

impl ApiSend for CreateModul {
    const ENDPOINT: &'static str = "/modules";

    fn endpoint(endpoint: &EndpointType) -> String {
        match endpoint {
            EndpointType::Create => format!("{}/create", Self::ENDPOINT),
            EndpointType::Update => format!("{}/update", Self::ENDPOINT),
        }
    }

    fn name(&self) -> &str {
        &self.name
    }
}

impl ApiSend for CreateTemplate {
    const ENDPOINT: &'static str = "/templates";

    fn endpoint(endpoint: &EndpointType) -> String {
        match endpoint {
            EndpointType::Create => format!("{}/create", Self::ENDPOINT),
            EndpointType::Update => format!("{}/update", Self::ENDPOINT),
        }
    }

    fn name(&self) -> &str {
        &self.name
    }
}

impl ApiSend for CreateRaw {
    const ENDPOINT: &'static str = "/raw";

    fn endpoint(endpoint: &EndpointType) -> String {
        match endpoint {
            EndpointType::Create => format!("{}/create", Self::ENDPOINT),
            EndpointType::Update => format!("{}/update", Self::ENDPOINT),
        }
    }

    fn name(&self) -> &str {
        &self.name
    }
}

impl ApiSend for CreatePackage {
    const ENDPOINT: &'static str = "/packages";

    fn endpoint(endpoint: &EndpointType) -> String {
        match endpoint {
            EndpointType::Create => format!("{}/create", Self::ENDPOINT),
            EndpointType::Update => format!("{}/update", Self::ENDPOINT),
        }
    }

    fn name(&self) -> &str {
        &self.name
    }
}

#[allow(clippy::too_many_arguments)]

pub(crate) async fn import(
    flake: Option<&str>,
    url: Option<&str>,
    hosts: &bool,
    profiles: &bool,
    modules: &bool,
    templates: &bool,
    raw: &bool,
    packages: &bool,
    all: &bool,
    endpoint: EndpointType,
) -> Result<(), ImportError> {
    let (_app, config) = Xanterella::init(RealCommandRunner, Device::Cli);

    let url = get_url(url, &config);

    let flake = get_flake(flake, &config);

    if !*hosts && !*profiles && !*modules && !*templates && !*raw && !*packages && !*all {
        import_hosts(&flake, &url, &endpoint).await?;

        import_profiles(&flake, &url, &endpoint).await?;

        import_modules(&flake, &url, &endpoint).await?;

        import_templates(&flake, &url, &endpoint).await?;

        import_raw(&flake, &url, &endpoint).await?;

        import_packages(&flake, &url, &endpoint).await?;
    } else {
        if *hosts || *all {
            import_hosts(&flake, &url, &endpoint).await?;
        }

        if *profiles || *all {
            import_profiles(&flake, &url, &endpoint).await?;
        }

        if *modules || *all {
            import_modules(&flake, &url, &endpoint).await?;
        }

        if *templates || *all {
            import_templates(&flake, &url, &endpoint).await?;
        }

        if *raw || *all {
            import_raw(&flake, &url, &endpoint).await?;
        }

        if *packages || *all {
            import_packages(&flake, &url, &endpoint).await?;
        }
    }

    Ok(())
}

pub(crate) async fn import_hosts(flake: &str, url: &str, endpoint: &EndpointType) -> Result<(), ImportError> {
    let mut prolyxena = FsData::new(flake);

    if let Err(e) = prolyxena.load() {
        eprintln!("Fehler: {}", e);

        return Err(ImportError::Prolyxena {
            e: e.to_string(),
        });
    }

    let extractor = Nixtractor::new(&mut prolyxena);

    let hosts = match extractor.await.extract_hosts().await {
        Ok(h) => h,
        Err(e) => {
            return Err(ImportError::Nixtractor {
                e: e.to_string(),
            });
        }
    };

    println!("Hosts OK");

    match send_to_api(hosts, url, endpoint).await {
        Ok(_) => {
            println!("Hosts Sent");

            Ok(())
        }
        Err(err) => {
            eprintln!("Fehler beim senden der Hosts: {:#?}", err);

            Err(err)
        }
    }
}

pub(crate) async fn import_profiles(flake: &str, url: &str, endpoint: &EndpointType) -> Result<(), ImportError> {
    let mut prolyxena = FsData::new(flake);

    if let Err(e) = prolyxena.load() {
        eprintln!("Fehler: {}", e);

        return Err(ImportError::Prolyxena {
            e: e.to_string(),
        });
    }

    let extractor = Nixtractor::new(&mut prolyxena);

    let profiles = match extractor.await.extract_profiles().await {
        Ok(h) => h,
        Err(e) => {
            return Err(ImportError::Nixtractor {
                e: e.to_string(),
            });
        }
    };

    println!("Profiles OK");

    match send_to_api(profiles, url, endpoint).await {
        Ok(_) => {
            println!("Profiles Sent");

            Ok(())
        }
        Err(err) => {
            eprintln!("Fehler beim senden der Profiles: {:#?}", err);

            Err(err)
        }
    }
}

pub(crate) async fn import_modules(flake: &str, url: &str, endpoint: &EndpointType) -> Result<(), ImportError> {
    let mut prolyxena = FsData::new(flake);

    if let Err(e) = prolyxena.load() {
        eprintln!("Fehler: {}", e);

        return Err(ImportError::Prolyxena {
            e: e.to_string(),
        });
    }

    let extractor = Nixtractor::new(&mut prolyxena);

    let modules = match extractor.await.extract_modules().await {
        Ok(h) => h,
        Err(e) => {
            return Err(ImportError::Nixtractor {
                e: e.to_string(),
            });
        }
    };

    println!("Modules OK");

    match send_to_api(modules, url, endpoint).await {
        Ok(_) => {
            println!("Modules Sent");

            Ok(())
        }
        Err(err) => {
            eprintln!("Fehler beim senden der Modules: {:#?}", err);

            Err(err)
        }
    }
}

pub(crate) async fn import_templates(flake: &str, url: &str, endpoint: &EndpointType) -> Result<(), ImportError> {
    let mut prolyxena = FsData::new(flake);

    if let Err(e) = prolyxena.load() {
        eprintln!("Fehler: {}", e);

        return Err(ImportError::Prolyxena {
            e: e.to_string(),
        });
    }

    let extractor = Nixtractor::new(&mut prolyxena);

    let modules = match extractor.await.extract_templates().await {
        Ok(h) => h,
        Err(e) => {
            return Err(ImportError::Nixtractor {
                e: e.to_string(),
            });
        }
    };

    println!("Templates OK");

    match send_to_api(modules, url, endpoint).await {
        Ok(_) => {
            println!("Templates Sent");

            Ok(())
        }
        Err(err) => {
            eprintln!("Fehler beim senden der Templates: {:#?}", err);

            Err(err)
        }
    }
}

pub(crate) async fn import_raw(flake: &str, url: &str, endpoint: &EndpointType) -> Result<(), ImportError> {
    let mut prolyxena = FsData::new(flake);

    let extractor = Nixtractor::new(&mut prolyxena);

    let raw = match extractor.await.extract_raw().await {
        Ok(r) => r,
        Err(e) => {
            return Err(ImportError::Nixtractor {
                e: e.to_string(),
            });
        }
    };

    println!("Raw Files OK");

    match send_to_api(raw, url, endpoint).await {
        Ok(_) => {
            println!("Raw Files Sent");

            Ok(())
        }
        Err(err) => {
            eprintln!("Fehler beim senden der Raw Files: {:#?}", err);

            Err(err)
        }
    }
}

pub(crate) async fn import_packages(flake: &str, url: &str, endpoint: &EndpointType) -> Result<(), ImportError> {
    let mut prolyxena = FsData::new(flake);

    prolyxena.set_expand(true);

    if let Err(e) = prolyxena.load() {
        eprintln!("Fehler: {}", e);

        return Err(ImportError::Prolyxena {
            e: e.to_string(),
        });
    }

    let extractor = Nixtractor::new(&mut prolyxena);

    let packages = match extractor.await.extract_packages().await {
        Ok(p) => p,
        Err(e) => {
            return Err(ImportError::Nixtractor {
                e: e.to_string(),
            });
        }
    };

    println!("Packages OK");

    match send_to_api(packages, url, endpoint).await {
        Ok(_) => {
            println!("Packages Sent");

            Ok(())
        }
        Err(err) => {
            eprintln!("Fehler beim senden der Packages: {:#?}", err);

            Err(err)
        }
    }
}

async fn send_to_api<I: ApiSend>(data: Vec<I>, url: &str, endpoint: &EndpointType) -> Result<(), ImportError> {
    if data.is_empty() {
        return Ok(());
    }

    match endpoint {
        EndpointType::Create => {
            let client = Client::new();

            let full_url = format!("http://{}{}", url, I::endpoint(endpoint));

            for i in data {
                let response = client.post(&full_url).json(&i).send().await.map_err(|source| ImportError::Request {
                    endpunkt: full_url.clone(),
                    name: i.name().to_string(),
                    source,
                })?;

                let status = response.status();

                if !status.is_success() {
                    let body = response.text().await.map_err(|source| ImportError::Request {
                        endpunkt: full_url.clone(),
                        name: i.name().to_string(),
                        source,
                    })?;

                    return Err(ImportError::Rejected {
                        endpunkt: full_url,
                        name: i.name().to_string(),
                        status,
                        body,
                    });
                }
            }
        }
        EndpointType::Update => {
            let client = Client::new();

            let mut to_send_data: Vec<I> = Vec::new();

            let full_url = format!("http://{}{}", url, I::endpoint(endpoint));

            let hash_url = format!("http://{}{}/hash", url, I::ENDPOINT);

            for i in data {
                let check = CompareHash {
                    name: i.name().to_owned(),
                    hash: content_hash(&serde_json::to_vec(&i).map_err(ImportError::Serialize)?),
                };

                let response =
                    client.post(&hash_url).json(&check).send().await.map_err(|source| ImportError::Request {
                        endpunkt: hash_url.clone(),
                        name: i.name().to_string(),
                        source,
                    })?;

                let status = response.status();

                if !status.is_success() {
                    let body = response.text().await.map_err(|source| ImportError::Request {
                        endpunkt: hash_url.clone(),
                        name: i.name().to_string(),
                        source,
                    })?;

                    return Err(ImportError::Rejected {
                        endpunkt: hash_url.clone(),
                        name: i.name().to_string(),
                        status,
                        body,
                    });
                }

                match response.json::<ImportOutcome>().await.map_err(|source| ImportError::Request {
                    endpunkt: hash_url.clone(),
                    name: i.name().to_string(),
                    source,
                })? {
                    ImportOutcome::Created => to_send_data.push(i),
                    ImportOutcome::Updated => to_send_data.push(i),
                    ImportOutcome::Unchanged => {}
                }
            }

            for i in to_send_data {
                let response = client.post(&full_url).json(&i).send().await.map_err(|source| ImportError::Request {
                    endpunkt: hash_url.clone(),
                    name: i.name().to_string(),
                    source,
                })?;

                let status = response.status();

                if !status.is_success() {
                    let body = response.text().await.map_err(|source| ImportError::Request {
                        endpunkt: hash_url.clone(),
                        name: i.name().to_string(),
                        source,
                    })?;

                    return Err(ImportError::Rejected {
                        endpunkt: hash_url.clone(),
                        name: i.name().to_string(),
                        status,
                        body,
                    });
                }
            }
        }
    }

    Ok(())
}

#[cfg(test)]

mod tests {

    use super::*;

    #[tokio::test]

    async fn update_uploads_only_created_or_changed_items() {
        use mockito::{Matcher, Server};
        use serde_json::json;

        let mut server = Server::new_async().await;

        for (outcome, uploads) in [("Created", 1), ("Updated", 1), ("Unchanged", 0)] {
            let item = CreateRaw {
                name: outcome.into(),
                path: "icon.bin".into(),
                content: vec![255],
                readable: false,
            };

            let hash = content_hash(&serde_json::to_vec(&item).unwrap());

            let check = server
                .mock("POST", "/raw/hash")
                .match_body(Matcher::Json(json!({"name":outcome,"hash":hash})))
                .with_body(json!(outcome).to_string())
                .create_async()
                .await;

            let upload = server
                .mock("POST", "/raw/update")
                .match_body(Matcher::Json(json!(item)))
                .expect(uploads)
                .create_async()
                .await;

            send_to_api(vec![item], &server.host_with_port(), &EndpointType::Update).await.unwrap();

            check.assert_async().await;

            upload.assert_async().await;
        }
    }

    #[tokio::test]

    async fn test_send_to_api_no_data() {
        let result = send_to_api::<CreateHost>(Vec::new(), "127.0.0.1", &EndpointType::Update);

        assert!(result.await.is_ok());
    }
}
