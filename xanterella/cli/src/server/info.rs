use comfy_table::{Cell, Table, presets::NOTHING};
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use tabled::{
    builder::Builder,
    settings::{Color, Style, object::Rows},
};
use thiserror::Error;
use xanterella_core::{
    Xanterella,
    xanterella::{Device, RealCommandRunner},
};

use crate::{commands::DisplayOption, get_url};

#[derive(Debug, Error)]

pub enum InfoError {
    #[error("Request-Fehler: Request fehlgeschlagen: {source}")]
    Request {
        #[source]
        source: reqwest::Error,
    },
    #[error("Server antwortet mit HTTP-Code {status}")]
    HTTP { status: StatusCode },
    #[error("Serverantwort konnte nicht als erwartetes JSON gelesen werden: {source}")]
    Decode {
        #[source]
        source: reqwest::Error,
    },

    #[error("Request-Fehler: Extraction fehlgeschlagen: {status}")]
    Extraction { status: StatusCode },
    #[error("Konnte Daten nicht serializieren(JSON): {0}")]
    SerializeJSON(#[from] serde_json::Error),
    #[error("Konnte Daten nicht serializieren(TOML): {0}")]
    SerializeTOML(#[from] toml::ser::Error),
}

#[derive(Deserialize, Serialize)]

struct HostList {
    hosts: Vec<ApiInfoHost>,
}

#[derive(Deserialize, Serialize, Clone)]

struct ApiInfoHost {
    pub hostname: String,
    pub ip: String,
    pub system: String,
    pub remote_deploy: bool,
}

#[derive(Deserialize, Serialize)]

struct ProfileList {
    profiles: Vec<ApiInfoProfile>,
}

#[derive(Deserialize, Serialize, Clone)]

struct ApiInfoProfile {
    pub name: String,
    pub dir: String,
}

#[derive(Deserialize, Serialize)]

struct ModuleList {
    modules: Vec<ApiInfoModule>,
}

#[derive(Deserialize, Serialize, Clone)]

struct ApiInfoModule {
    pub name: String,
    pub desc: String,
}

#[derive(Deserialize, Serialize)]

struct TemplateList {
    templates: Vec<ApiInfoTemplate>,
}

#[derive(Deserialize, Serialize, Clone)]

struct ApiInfoTemplate {
    pub name: String,
    pub path: String,
}

#[derive(Deserialize, Serialize)]

struct RawList {
    #[serde(rename = "raw")]
    raws: Vec<ApiInfoRaw>,
}

#[derive(Deserialize, Serialize, Clone)]

struct ApiInfoRaw {
    pub name: String,
    pub path: String,
    pub readable: bool,
}

#[derive(Deserialize, Serialize)]

struct PackageList {
    packages: Vec<ApiInfoPackage>,
}

#[derive(Deserialize, Serialize, Clone)]

struct ApiInfoPackage {
    pub name: String,
    pub url: String,
    pub flake: bool,
}

pub(crate) async fn show_hosts(url: Option<&str>, display: &DisplayOption) -> Result<(), InfoError> {
    let (_app, config) = Xanterella::init(RealCommandRunner, Device::Cli);

    let client = Client::new();

    let response = client.get(format!("http://{}/hosts", get_url(url, &config))).send().await.map_err(|source| {
        InfoError::Request {
            source,
        }
    })?;

    let status = response.status();

    if !status.is_success() {
        return Err(InfoError::HTTP {
            status,
        });
    }

    let list = response.json::<HostList>().await.map_err(|source| InfoError::Decode {
        source,
    })?;

    eprintln!("Hosts extracted");

    if list.hosts.is_empty() && matches!(display, DisplayOption::Simple | DisplayOption::Default) {
        eprintln!("Keine Einträge");

        return Ok(());
    }

    match display {
        DisplayOption::Simple => {
            let mut table = Table::new();

            table.load_style(NOTHING).set_header(["NAME", "IP", "SYSTEM", "REMOTE"]);

            for host in list.hosts {
                table.add_row([
                    Cell::new(host.hostname),
                    Cell::new(host.ip),
                    Cell::new(host.system),
                    Cell::new(if host.remote_deploy { "True" } else { "False" }),
                ]);
            }

            println!("{}", table);
        }
        DisplayOption::Default => {
            let mut builder = Builder::default();

            builder.push_record(["NAME", "IP", "SYSTEM", "REMOTE"]);

            for host in list.hosts.clone() {
                builder.push_record([
                    host.hostname,
                    host.ip,
                    host.system,
                    if host.remote_deploy { String::from("REMOTE") } else { String::from("LOCAL") },
                ]);
            }

            let mut table = builder.build();

            table.with(Style::rounded());

            table.modify(Rows::first(), Color::BOLD);

            for (num, host) in list.hosts.into_iter().enumerate() {
                if host.remote_deploy {
                    table.modify((num + 1, 3), Color::FG_GREEN);
                } else {
                    table.modify((num + 1, 3), Color::FG_BLUE);
                }
            }

            println!("{}", table);
        }
        DisplayOption::Json => {
            println!("{}", serde_json::to_string_pretty(&list).map_err(InfoError::SerializeJSON)?);
        }
        DisplayOption::Toml => {
            println!("{}", toml::to_string_pretty(&list).map_err(InfoError::SerializeTOML)?);
        }
    }

    Ok(())
}

pub(crate) async fn show_profiles(url: Option<&str>, display: &DisplayOption) -> Result<(), InfoError> {
    let (_app, config) = Xanterella::init(RealCommandRunner, Device::Cli);

    let client = Client::new();

    let response = client.get(format!("http://{}/profiles", get_url(url, &config))).send().await.map_err(|source| {
        InfoError::Request {
            source,
        }
    })?;

    let status = response.status();

    if !status.is_success() {
        return Err(InfoError::HTTP {
            status,
        });
    }

    let list = response.json::<ProfileList>().await.map_err(|source| InfoError::Decode {
        source,
    })?;

    eprintln!("Profiles extracted");

    if list.profiles.is_empty() && matches!(display, DisplayOption::Simple | DisplayOption::Default) {
        eprintln!("Keine Einträge");

        return Ok(());
    }

    match display {
        DisplayOption::Simple => {
            let mut table = Table::new();

            table.load_style(NOTHING).set_header(["NAME", "DIR"]);

            for profile in list.profiles {
                table.add_row([Cell::new(profile.name), Cell::new(profile.dir)]);
            }

            println!("{}", table);
        }
        DisplayOption::Default => {
            let mut builder = Builder::default();

            builder.push_record(["NAME", "DIR"]);

            for profile in list.profiles {
                builder.push_record([profile.name, profile.dir]);
            }

            let mut table = builder.build();

            table.with(Style::rounded());

            table.modify(Rows::first(), Color::BOLD);

            println!("{}", table);
        }
        DisplayOption::Json => {
            println!("{}", serde_json::to_string_pretty(&list).map_err(InfoError::SerializeJSON)?);
        }
        DisplayOption::Toml => {
            println!("{}", toml::to_string_pretty(&list).map_err(InfoError::SerializeTOML)?);
        }
    }

    Ok(())
}

pub(crate) async fn show_modules(url: Option<&str>, display: &DisplayOption) -> Result<(), InfoError> {
    let (_app, config) = Xanterella::init(RealCommandRunner, Device::Cli);

    let client = Client::new();

    let response = client.get(format!("http://{}/modules", get_url(url, &config))).send().await.map_err(|source| {
        InfoError::Request {
            source,
        }
    })?;

    let status = response.status();

    if !status.is_success() {
        return Err(InfoError::HTTP {
            status,
        });
    }

    let list = response.json::<ModuleList>().await.map_err(|source| InfoError::Decode {
        source,
    })?;

    eprintln!("Modules extracted");

    if list.modules.is_empty() && matches!(display, DisplayOption::Simple | DisplayOption::Default) {
        eprintln!("Keine Einträge");

        return Ok(());
    }

    match display {
        DisplayOption::Simple => {
            let mut table = Table::new();

            table.load_style(NOTHING).set_header(["NAME", "DESC"]);

            for module in list.modules {
                table.add_row([Cell::new(module.name), Cell::new(module.desc)]);
            }

            println!("{}", table);
        }
        DisplayOption::Default => {
            let mut builder = Builder::default();

            builder.push_record(["NAME", "DESC"]);

            for module in list.modules {
                builder.push_record([module.name, module.desc]);
            }

            let mut table = builder.build();

            table.with(Style::rounded());

            table.modify(Rows::first(), Color::BOLD);

            println!("{}", table);
        }
        DisplayOption::Json => {
            println!("{}", serde_json::to_string_pretty(&list).map_err(InfoError::SerializeJSON)?);
        }
        DisplayOption::Toml => {
            println!("{}", toml::to_string_pretty(&list).map_err(InfoError::SerializeTOML)?);
        }
    }

    Ok(())
}

pub(crate) async fn show_templates(url: Option<&str>, display: &DisplayOption) -> Result<(), InfoError> {
    let (_app, config) = Xanterella::init(RealCommandRunner, Device::Cli);

    let client = Client::new();

    let response =
        client.get(format!("http://{}/templates", get_url(url, &config))).send().await.map_err(|source| {
            InfoError::Request {
                source,
            }
        })?;

    let status = response.status();

    if !status.is_success() {
        return Err(InfoError::HTTP {
            status,
        });
    }

    let list = response.json::<TemplateList>().await.map_err(|source| InfoError::Decode {
        source,
    })?;

    eprintln!("Templates extracted");

    if list.templates.is_empty() && matches!(display, DisplayOption::Simple | DisplayOption::Default) {
        eprintln!("Keine Einträge");

        return Ok(());
    }

    match display {
        DisplayOption::Simple => {
            let mut table = Table::new();

            table.load_style(NOTHING).set_header(["NAME", "PATH"]);

            for template in list.templates {
                table.add_row([Cell::new(template.name), Cell::new(template.path)]);
            }

            println!("{}", table);
        }
        DisplayOption::Default => {
            let mut builder = Builder::default();

            builder.push_record(["NAME", "PATH"]);

            for template in list.templates {
                builder.push_record([template.name, template.path]);
            }

            let mut table = builder.build();

            table.with(Style::rounded());

            table.modify(Rows::first(), Color::BOLD);

            println!("{}", table);
        }
        DisplayOption::Json => {
            println!("{}", serde_json::to_string_pretty(&list).map_err(InfoError::SerializeJSON)?);
        }
        DisplayOption::Toml => {
            println!("{}", toml::to_string_pretty(&list).map_err(InfoError::SerializeTOML)?);
        }
    }

    Ok(())
}

pub(crate) async fn show_raw_files(url: Option<&str>, display: &DisplayOption) -> Result<(), InfoError> {
    let (_app, config) = Xanterella::init(RealCommandRunner, Device::Cli);

    let client = Client::new();

    let response = client.get(format!("http://{}/raw", get_url(url, &config))).send().await.map_err(|source| {
        InfoError::Request {
            source,
        }
    })?;

    let status = response.status();

    if !status.is_success() {
        return Err(InfoError::HTTP {
            status,
        });
    }

    let list = response.json::<RawList>().await.map_err(|source| InfoError::Decode {
        source,
    })?;

    eprintln!("Raw-Files extracted");

    if list.raws.is_empty() && matches!(display, DisplayOption::Simple | DisplayOption::Default) {
        eprintln!("Keine Einträge");

        return Ok(());
    }

    match display {
        DisplayOption::Simple => {
            let mut table = Table::new();

            table.load_style(NOTHING).set_header(["NAME", "PATH", "READABLE"]);

            for raw in list.raws {
                table.add_row([
                    Cell::new(raw.name),
                    Cell::new(raw.path),
                    Cell::new(if raw.readable { "True" } else { "False" }),
                ]);
            }

            println!("{}", table);
        }
        DisplayOption::Default => {
            let mut builder = Builder::default();

            builder.push_record(["NAME", "PATH", "READABLE"]);

            for raw in list.raws.clone() {
                builder.push_record([
                    raw.name,
                    raw.path,
                    if raw.readable { String::from("True") } else { String::from("False") },
                ]);
            }

            let mut table = builder.build();

            table.with(Style::rounded());

            table.modify(Rows::first(), Color::BOLD);

            for (num, raw) in list.raws.into_iter().enumerate() {
                if raw.readable {
                    table.modify((num + 1, 2), Color::FG_GREEN);
                } else {
                    table.modify((num + 1, 2), Color::FG_RED);
                }
            }

            println!("{}", table);
        }
        DisplayOption::Json => {
            println!("{}", serde_json::to_string_pretty(&list).map_err(InfoError::SerializeJSON)?);
        }
        DisplayOption::Toml => {
            println!("{}", toml::to_string_pretty(&list).map_err(InfoError::SerializeTOML)?);
        }
    }

    Ok(())
}

pub(crate) async fn show_packages(url: Option<&str>, display: &DisplayOption) -> Result<(), InfoError> {
    let (_app, config) = Xanterella::init(RealCommandRunner, Device::Cli);

    let client = Client::new();

    let response = client.get(format!("http://{}/packages", get_url(url, &config))).send().await.map_err(|source| {
        InfoError::Request {
            source,
        }
    })?;

    let status = response.status();

    if !status.is_success() {
        return Err(InfoError::HTTP {
            status,
        });
    }

    let list = response.json::<PackageList>().await.map_err(|source| InfoError::Decode {
        source,
    })?;

    eprintln!("Packages extracted");

    if list.packages.is_empty() && matches!(display, DisplayOption::Simple | DisplayOption::Default) {
        eprintln!("Keine Einträge");

        return Ok(());
    }

    match display {
        DisplayOption::Simple => {
            let mut table = Table::new();

            table.load_style(NOTHING).set_header(["NAME", "URL", "FLAKE"]);

            for package in list.packages {
                table.add_row([
                    Cell::new(package.name),
                    Cell::new(package.url),
                    Cell::new(package.flake.to_string()),
                ]);
            }

            println!("{}", table);
        }
        DisplayOption::Default => {
            let mut builder = Builder::default();

            builder.push_record(["NAME", "URL", "FLAKE"]);

            for package in list.packages.clone() {
                builder.push_record([package.name, package.url, package.flake.to_string()]);
            }

            let mut table = builder.build();

            table.with(Style::rounded());

            table.modify(Rows::first(), Color::BOLD);

            for (num, package) in list.packages.into_iter().enumerate() {
                if package.flake {
                    table.modify((num + 1, 2), Color::FG_GREEN);
                } else {
                    table.modify((num + 1, 2), Color::FG_RED);
                }
            }

            println!("{}", table);
        }
        DisplayOption::Json => {
            println!("{}", serde_json::to_string_pretty(&list).map_err(InfoError::SerializeJSON)?);
        }
        DisplayOption::Toml => {
            println!("{}", toml::to_string_pretty(&list).map_err(InfoError::SerializeTOML)?);
        }
    }

    Ok(())
}
