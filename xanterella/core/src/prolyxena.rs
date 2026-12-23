use std::{collections::hash_map::DefaultHasher, fmt::Write, fs, path::PathBuf, str::from_utf8};

use prolyxena::engine::{
    core::NixValue,
    formater::core::Format,
    generator::query::{Query, SearchContent, SearchObjekt},
    lexer::vfs::*,
};
use serde::*;
use serde_json::Value;
use thiserror::Error;
use tokio::task::spawn_blocking;
use walkdir::{DirEntry, WalkDir};

use crate::{
    database::db::{DBHost, DBModul, DBPackage, DBProfile, DBRaw, DBTemplate},
    generate::NixValuesExtract,
};

pub struct Nixtractor<'a> {
    pub prolyxena: &'a mut FsData,
}

#[derive(Debug, Error)]

pub enum ExtractError {
    #[error("Error beim extrahieren von {extype}: {e}")]
    Extraction { extype: String, e: String },

    #[error("Nicht genau 1 Ergebnis, weiter Verarbeitung unmöglich. Anzahl: {anzahl}")]
    Single { anzahl: usize },

    #[error("Prolyxena: Suche ist fehlgeschlagen: {e}")]
    ProlyxenaSearch { e: String },

    #[error("Prolyxena ist fehlgeschlagen: {e}")]
    Prolyxena { e: String },

    #[error("Verarbeitung fehlgeschlagen: Keine Daten in/im '{path}'")]
    ExtractPath { path: String },

    #[error("Verarbeitung fehlgeschlagen: Konnte dateien nicht erfassen: {e}")]
    ExtractFiles { e: String },

    #[error("Verarbeitung fehlgeschlagen: Konnte das '{element}' Element nicht extrahieren")]
    ExtractElement { element: String },

    #[error("Verarbeitung fehlgeschlagen: Konnte die Dateiendung nicht extrahieren/entfernen")]
    ExtractEnding,

    #[error("Write! ist fehlgeschlagen. Versuche es erneut: {e}")]
    Write { e: String },
}

pub trait CheckValidity {
    fn check_nix(&self) -> Result<(), String>;
}

#[derive(Debug, Serialize, Deserialize)]

pub struct CreateHost {
    pub hostname: String,
    pub ip: String,
    pub system: String,
    pub remote_deploy: bool,
    pub profiles: Vec<Value>,
    pub hardware: Vec<Value>,
    pub options: Vec<Value>,
    pub config: Vec<Value>,
    pub imports: Vec<Value>,
}

impl From<DBHost> for CreateHost {
    fn from(db_host: DBHost) -> Self {
        Self {
            hostname: db_host.hostname,
            ip: db_host.ip,
            system: db_host.system,
            remote_deploy: db_host.remote_deploy,
            profiles: db_host.profiles.0,
            hardware: db_host.hardware.0,
            options: db_host.options.0,
            config: db_host.config.0,
            imports: db_host.imports.0,
        }
    }
}

impl CheckValidity for CreateHost {
    fn check_nix(&self) -> Result<(), String> {
        let _ = &self.profiles.format_nix_values()?;

        let _ = &self.hardware.format_nix_values()?;

        let _ = &self.options.format_nix_values()?;

        let _ = &self.config.format_nix_values()?;

        let _ = &self.imports.format_nix_values()?;

        Ok(())
    }
}

#[derive(Debug, Serialize, Deserialize)]

pub struct CreateProfile {
    pub name: String,
    pub dir: String,
    pub options: Vec<Value>,
}

impl From<DBProfile> for CreateProfile {
    fn from(db_profile: DBProfile) -> Self {
        Self {
            name: db_profile.name,
            dir: db_profile.dir,
            options: db_profile.options.0,
        }
    }
}

impl CheckValidity for CreateProfile {
    fn check_nix(&self) -> Result<(), String> {
        let _ = &self.options.format_nix_values()?;

        Ok(())
    }
}

#[derive(Debug, Serialize, Deserialize)]

pub struct CreateModul {
    pub name: String,
    pub desc: String,
    pub category: String,
    pub options: Vec<Value>,
    pub config: Vec<Value>,
}

impl From<DBModul> for CreateModul {
    fn from(db_modul: DBModul) -> Self {
        Self {
            name: db_modul.name,
            desc: db_modul.desc,
            category: db_modul.category,
            options: db_modul.options.0,
            config: db_modul.config.0,
        }
    }
}

impl CheckValidity for CreateModul {
    fn check_nix(&self) -> Result<(), String> {
        let _ = &self.options.format_nix_values()?;

        let _ = &self.config.format_nix_values()?;

        Ok(())
    }
}

#[derive(Debug, Serialize, Deserialize)]

pub struct CreateTemplate {
    pub name: String,
    pub path: String,
    pub config: Vec<Value>,
}

impl From<DBTemplate> for CreateTemplate {
    fn from(db_template: DBTemplate) -> Self {
        Self {
            name: db_template.name,
            path: db_template.path,
            config: db_template.config.0,
        }
    }
}

impl CheckValidity for CreateTemplate {
    fn check_nix(&self) -> Result<(), String> {
        let _ = &self.config.format_nix_values()?;

        Ok(())
    }
}

#[derive(Debug, Serialize, Deserialize)]

pub struct CreateRaw {
    pub name: String,
    pub path: String,
    pub content: Vec<u8>,
    pub readable: bool,
}

impl From<DBRaw> for CreateRaw {
    fn from(db_raw: DBRaw) -> Self {
        Self {
            name: db_raw.name,
            path: db_raw.path,
            content: db_raw.content,
            readable: db_raw.readable,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]

pub struct CreatePackage {
    pub name: String,
    pub url: String,
    pub flake: bool,
    pub follows: Vec<Value>,
}

impl CheckValidity for CreatePackage {
    fn check_nix(&self) -> Result<(), String> {
        let _ = &self.follows.format_nix_values()?;

        Ok(())
    }
}

impl From<DBPackage> for CreatePackage {
    fn from(db_package: DBPackage) -> Self {
        Self {
            name: db_package.name,
            url: db_package.url,
            flake: db_package.flake,
            follows: db_package.follows.0,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]

pub struct CompareHash {
    pub name: String,
    pub hash: String,
}

impl<'a> Nixtractor<'a> {
    pub async fn new(prolyxena: &'a mut FsData) -> Self {
        Nixtractor {
            prolyxena,
        }
    }

    /// This function is used to extract all information from the Nix Config to generate an output
    /// design for the Database.
    /// This Output includes:
    ///     Name(hostname): The Name of the Client,
    ///     IP:             The Ip of the Client(currently it uses the hostname(DNS)),
    ///     System:         The Type of System of the Client(x86_64-linux for example),
    ///     Remote-Deploy:  If the Client is being remote deployed via Colmena,
    ///     Profiles:       What Profiles are imported,
    ///     Hardware:       A Copy of the hardware-configuration.nix,
    ///     Config:         A Copy of the configuration.nix,
    ///     Imports:        The Modules/Imports in the hosts.nix and colmena-hosts.nix

    pub async fn extract_hosts(&mut self) -> Result<Vec<CreateHost>, ExtractError> {
        let mut hosts: Vec<CreateHost> = Vec::new();

        let mut conf_file_path = String::with_capacity(128);

        let dir_host = self.prolyxena.fsnodes.search_dir("hosts").map_err(|e| ExtractError::ProlyxenaSearch {
            e,
        })?;

        check_single(&dir_host)?;

        let app_files = self.list_hosts_apps_files()?;

        let files_of_hosts =
            self.prolyxena.fsnodes.dir_list_files(&dir_host[0]).map_err(|e| ExtractError::Prolyxena {
                e,
            })?;

        if files_of_hosts.is_empty() {
            return Err(ExtractError::ExtractPath {
                path: String::from("Hosts Ordner"),
            });
        }

        for i in files_of_hosts {
            let mut profiles = Vec::new();

            let mut hardware = Vec::new();

            let mut options = Vec::new();

            let mut config = Vec::new();

            let mut imports = Vec::new();

            let mut system = String::new();

            let mut remote_deploy = false;

            let host_name =
                i.split('/').next_back().expect("Extracting Hosts: Konnte das letzte Element nicht extrahieren");

            conf_file_path.clear();

            write!(&mut conf_file_path, "hosts/{}/configuration.nix", host_name).map_err(|e| ExtractError::Write {
                e: e.to_string(),
            })?;

            let config_file = match self.prolyxena.search_tree(&conf_file_path) {
                Ok(file) => file,
                Err(e) => {
                    eprintln!("Warnung: Überspringe Host '{}' - {}", host_name, e);

                    continue;
                }
            };

            config.push(serde_json::json!(config_file.clone()));

            let filtered_content = config_file.query_exact_mut(&["imports"]);

            if let Some(NixValue::List(list)) = filtered_content.first() {
                for item in list.iter() {
                    profiles.push(serde_json::json!(item));
                }
            }

            conf_file_path.clear();

            write!(&mut conf_file_path, "hosts/{}/hardware-configuration.nix", host_name).map_err(|e| {
                ExtractError::Write {
                    e: e.to_string(),
                }
            })?;

            match self.prolyxena.search_tree(&conf_file_path) {
                Ok(file) => hardware.push(serde_json::json!(file)),
                Err(e) => {
                    eprintln!(
                        "Extraction-Fehler: Keine Hardware-Configuration File found for Host: '{}'. {}",
                        host_name, e
                    );
                }
            };

            let host_app_file = app_files.iter().find(|f| f.contains(&i));

            if let Some(o) = host_app_file {
                let file_path = format!("profiles/apps/{}", o);

                if let Ok(file) = self.prolyxena.search_tree(&file_path) {
                    let filtered_content = file.query_exact_mut(&["config", "xanterella"]);

                    if let Some(NixValue::AttrSet(map)) = filtered_content.first() {
                        options.push(serde_json::json!(map));
                    }
                } else {
                    eprintln!(
                        "Extracting Hosts: App-Datei '{}' konnte im VFS unter '{:#?}' nicht geladen werden.",
                        o, host_app_file
                    );
                }
            }

            let flake_dir =
                self.prolyxena.fsnodes.search_dir("flake-modules").map_err(|e| ExtractError::ProlyxenaSearch {
                    e,
                })?;

            check_single(&flake_dir)?;

            conf_file_path.clear();

            write!(&mut conf_file_path, "{}/hosts.nix", flake_dir[0]).map_err(|e| ExtractError::Write {
                e: e.to_string(),
            })?;

            let flake_hosts = match self.prolyxena.search_tree(&conf_file_path) {
                Ok(h) => h,
                Err(err) => {
                    eprintln!("Extraction-Fehler: Hosts.nix konnte nicht gefunden werden: {}", err);

                    continue;
                }
            };

            if check_single(&flake_hosts.query_exact_mut(&["flake", "nixosConfigurations", host_name])).is_ok() {
                let with_system = flake_hosts.query_exact_mut(&["flake", "nixosConfigurations", host_name, "system"]);

                match check_single(&with_system) {
                    Ok(_) => {
                        let sys_string = with_system[0].format_nix(0);

                        let mut sys_chars = sys_string.trim().chars();

                        sys_chars.next();

                        sys_chars.next_back();

                        system.push_str(sys_chars.as_str());
                    }
                    Err(err) => {
                        eprintln!("Extraction-Fehler: Host {} hat kein angegebenes System: {}", host_name, err);

                        continue;
                    }
                };

                let hosts_imports =
                    flake_hosts.query_exact_mut(&["flake", "nixosConfigurations", host_name, "modules"]);

                match check_single(&hosts_imports) {
                    Ok(_) => {
                        if let Some(NixValue::List(list)) = hosts_imports.first() {
                            for item in list.iter() {
                                imports.push(serde_json::json!(item));
                            }
                        }
                    }
                    Err(err) => {
                        eprintln!("Extraction-Fehler: Host {} hat keine Imports/Module: {}", host_name, err);

                        continue;
                    }
                }
            } else {
                eprintln!(
                    "Extraction-Fehler: Host {} hat keinen Eintrag in der Hosts.nix. Colmena-Fallback",
                    host_name
                );

                conf_file_path.clear();

                write!(&mut conf_file_path, "{}/colmena-hosts.nix", flake_dir[0]).map_err(|e| ExtractError::Write {
                    e: e.to_string(),
                })?;

                let colmena_hosts = match self.prolyxena.search_tree(&conf_file_path) {
                    Ok(c) => c,
                    Err(err) => {
                        eprintln!("Extraction-Fehler: Colmena-hosts.nix konnte nicht gefunden werden: {}", err);

                        continue;
                    }
                };

                system.push_str("x86_64-linux");

                let hosts_imports = colmena_hosts.query_exact_mut(&[host_name, "imports"]);

                match check_single(&hosts_imports) {
                    Ok(_) => {
                        if let Some(NixValue::List(list)) = hosts_imports.first() {
                            for item in list.iter() {
                                imports.push(serde_json::json!(item));
                            }
                        }
                    }
                    Err(err) => {
                        eprintln!(
                            "Extraction-Fehler: Host {} hat auch keinen Eintrag in der Colmena-hosts.nix: {}",
                            host_name, err
                        );

                        continue;
                    }
                }
            }

            conf_file_path.clear();

            write!(&mut conf_file_path, "{}/colmena-hosts.nix", flake_dir[0]).map_err(|e| ExtractError::Write {
                e: e.to_string(),
            })?;

            let colmena_hosts = match self.prolyxena.search_tree(&conf_file_path) {
                Ok(h) => h,
                Err(err) => {
                    eprintln!("Extraction-Fehler: Colmena-hosts.nix konnte nicht gefunden werden: {}", err);

                    continue;
                }
            };

            let build_on_target = colmena_hosts.query_exact_mut(&[host_name, "deployment", "buildOnTarget"]);

            match check_single(&build_on_target) {
                Ok(_) => {
                    let outcome = build_on_target[0].format_nix(0);

                    if outcome.contains("true") {
                        remote_deploy = true;
                    } else if outcome.contains("false") {
                    } else {
                        eprintln!(
                            "Extraction-Fehler: Host {} hat keinen validen Eintrag zu Remote-Deployment. Wird nicht als Builder eingetragen",
                            host_name
                        );
                    }
                }
                Err(err) => {
                    eprintln!(
                        "Extraction-Fehler: Host {} hat keinen Eintrag zu Remote-Deployment. Wird nicht als Builder eingetragen: {}",
                        host_name, err
                    );
                }
            }

            hosts.push(CreateHost {
                hostname: host_name.to_string(),
                ip: host_name.to_string(),
                system: system.to_string(),
                remote_deploy,
                profiles,
                hardware,
                options,
                config,
                imports,
            });
        }

        Ok(hosts)
    }

    fn list_hosts_apps_files(&mut self) -> Result<Vec<String>, ExtractError> {
        let mut dir = self.prolyxena.fsnodes.search_dir("apps").map_err(|e| ExtractError::ProlyxenaSearch {
            e,
        })?;

        dir.retain(|f| f.contains("profiles"));

        let path;

        if let Some(first) = dir.first() {
            if first.is_empty() {
                return Err(ExtractError::ExtractPath {
                    path: String::from("profiles/apps/"),
                });
            }

            path = first;
        } else {
            return Err(ExtractError::ExtractElement {
                element: String::from("erste"),
            });
        }

        self.prolyxena.fsnodes.dir_list_files(path).map_err(|e| ExtractError::Prolyxena {
            e,
        })
    }

    pub async fn extract_profiles(&mut self) -> Result<Vec<CreateProfile>, ExtractError> {
        let mut profiles: Vec<CreateProfile> = Vec::new();

        let dir_profiles =
            self.prolyxena.fsnodes.search_dir("profiles").map_err(|e| ExtractError::ProlyxenaSearch {
                e,
            })?;

        check_single(&dir_profiles)?;

        let profiles_files =
            self.prolyxena.fsnodes.dir_list_files(&dir_profiles[0]).map_err(|e| ExtractError::Prolyxena {
                e,
            })?;

        if profiles_files.is_empty() {
            return Err(ExtractError::ExtractPath {
                path: String::from("Profile Ordner"),
            });
        }

        let mut files_with_full_name = Vec::new();

        for i in profiles_files {
            files_with_full_name.push(format!("profiles/{}", i));
        }

        for i in files_with_full_name {
            if i.ends_with(".nix") {
                let mut options = Vec::new();

                let name = match i.split('/').next_back() {
                    Some(p) => p.trim_end_matches(".nix"),
                    None => return Err(ExtractError::ExtractEnding),
                };

                let profile_file = self.prolyxena.search_tree(&i).map_err(|e| ExtractError::ProlyxenaSearch {
                    e,
                })?;

                options.push(serde_json::json!(profile_file));

                profiles.push(CreateProfile {
                    name: name.to_string(),
                    dir: String::from("base"),
                    options,
                });
            } else {
                let mut files_with_full_name_inner = Vec::new();

                let files_depth = self.prolyxena.fsnodes.dir_list_files(&i).map_err(|e| ExtractError::Prolyxena {
                    e,
                })?;

                for j in files_depth {
                    files_with_full_name_inner.push(format!("{}/{}", i, j));
                }

                for j in files_with_full_name_inner {
                    let mut options = Vec::new();

                    let dir = i.rsplit('/').next().filter(|dir| !dir.is_empty()).ok_or_else(|| {
                        ExtractError::ExtractElement {
                            element: format!("Kategorie im Pfad '{i}'"),
                        }
                    })?;

                    let name = match j.split('/').next_back() {
                        Some(p) => p.trim_end_matches(".nix"),
                        None => return Err(ExtractError::ExtractEnding),
                    };

                    let profile_file = self.prolyxena.search_tree(&j).map_err(|e| ExtractError::ProlyxenaSearch {
                        e,
                    })?;

                    options.push(serde_json::json!(profile_file));

                    profiles.push(CreateProfile {
                        name: name.to_string(),
                        dir: dir.to_string(),
                        options,
                    });
                }
            }
        }

        Ok(profiles)
    }

    pub async fn extract_modules(&mut self) -> Result<Vec<CreateModul>, ExtractError> {
        let mut modules: Vec<CreateModul> = Vec::new();

        let main_dir = self.prolyxena.fsnodes.search_dir("modules").map_err(|e| ExtractError::ProlyxenaSearch {
            e,
        })?;

        check_single(&main_dir)?;

        let dirs = self.prolyxena.fsnodes.dir_list_files(&main_dir[0]).map_err(|e| ExtractError::Prolyxena {
            e,
        })?;

        if dirs.is_empty() {
            return Err(ExtractError::ExtractPath {
                path: String::from("Modul Ordner"),
            });
        }

        for i in dirs {
            let full_dir_name = format!("modules/{}", i);

            let files = if !i.ends_with(".nix") {
                self.prolyxena.fsnodes.dir_list_files(&full_dir_name).map_err(|e| ExtractError::Prolyxena {
                    e,
                })?
            } else {
                continue;
            };

            for j in files {
                if j.contains("default.nix") {
                    continue;
                }

                let file_name = format!("{}/{}", full_dir_name, j);

                if file_name.ends_with(".nix") {
                    let mut options = Vec::new();

                    let mut config = Vec::new();

                    let name = match file_name.split('/').next_back() {
                        Some(p) => p.trim_end_matches(".nix"),
                        None => return Err(ExtractError::ExtractEnding),
                    };

                    let modul_file =
                        self.prolyxena.search_tree(&file_name).map_err(|e| ExtractError::ProlyxenaSearch {
                            e,
                        })?;

                    let filtered_content = modul_file.query_exact_mut(&["options", "xanterella"]);

                    if let Some(NixValue::AttrSet(map)) = filtered_content.first() {
                        options.push(serde_json::json!(map));
                    }

                    config.push(serde_json::json!(modul_file));

                    modules.push(CreateModul {
                        name: name.to_string(),
                        desc: String::new(),
                        category: i.to_string(),
                        options,
                        config,
                    });
                } else {
                    let files_depth =
                        self.prolyxena.fsnodes.dir_list_files(&file_name).map_err(|e| ExtractError::Prolyxena {
                            e,
                        })?;

                    for k in files_depth {
                        if k.contains("default.nix") {
                            continue;
                        }

                        let category = format!("{}/{}", i, j);

                        let mut options = Vec::new();

                        let mut config = Vec::new();

                        let name = match k.split('/').next_back() {
                            Some(p) => p.trim_end_matches(".nix"),
                            None => return Err(ExtractError::ExtractEnding),
                        };

                        let file_name_inner = format!("{}/{}", file_name, k);

                        let modul_file = self.prolyxena.search_tree(&file_name_inner).map_err(|e| {
                            ExtractError::ProlyxenaSearch {
                                e,
                            }
                        })?;

                        let filtered_content = modul_file.query_exact_mut(&["options", "xanterella"]);

                        if let Some(NixValue::AttrSet(map)) = filtered_content.first() {
                            options.push(serde_json::json!(map));
                        }

                        config.push(serde_json::json!(modul_file));

                        modules.push(CreateModul {
                            name: name.to_string(),
                            desc: String::new(),
                            category,
                            options,
                            config,
                        });
                    }
                }
            }
        }

        Ok(modules)
    }

    pub async fn extract_templates(&mut self) -> Result<Vec<CreateTemplate>, ExtractError> {
        let mut templates: Vec<CreateTemplate> = Vec::new();

        let flake_path =
            self.prolyxena.fsnodes.search_file("flake.nix").map_err(|e| ExtractError::ProlyxenaSearch {
                e,
            })?;

        check_single(&flake_path)?;

        let flake = self.prolyxena.search_tree(&flake_path[0]).map_err(|e| ExtractError::ProlyxenaSearch {
            e,
        })?;

        templates.push(CreateTemplate {
            name: "flake.nix".to_string(),
            path: flake_path[0].to_string(),
            config: vec![serde_json::json!(flake)],
        });

        let flake_dir =
            self.prolyxena.fsnodes.search_dir("flake-modules").map_err(|e| ExtractError::ProlyxenaSearch {
                e,
            })?;

        check_single(&flake_dir)?;

        let mut flake_parts =
            self.prolyxena.fsnodes.dir_list_files(&flake_dir[0]).map_err(|e| ExtractError::Prolyxena {
                e,
            })?;

        if flake_parts.is_empty() {
            return Err(ExtractError::ExtractPath {
                path: String::from("flake parts \"flake-modules\""),
            });
        }

        flake_parts.retain(|f| !f.contains("host"));

        for i in flake_parts {
            let path = format!("flake-modules/{}", i);

            let template_file = self.prolyxena.search_tree(&path).map_err(|e| ExtractError::ProlyxenaSearch {
                e,
            })?;

            templates.push(CreateTemplate {
                name: i.to_string(),
                path,
                config: vec![serde_json::json!(template_file)],
            });
        }

        Ok(templates)
    }

    pub async fn extract_raw(&mut self) -> Result<Vec<CreateRaw>, ExtractError> {
        let mut raw: Vec<CreateRaw> = Vec::new();

        let files = Self::extract_files_rec(self.prolyxena.path.clone()).await?;

        let path_prefix = PathBuf::from(&self.prolyxena.path);

        for i in files {
            let path = match PathBuf::from(&i).strip_prefix(&path_prefix) {
                Ok(stripped) => stripped.to_string_lossy().into_owned(),
                Err(err) => {
                    eprintln!(
                        "Extraction-Fehler: Raw-File '{:#?}' Dateipfad konnte nicht korrigiert werden: '{}' Überspringe Datei",
                        i, err
                    );

                    continue;
                }
            };

            let name = match PathBuf::from(&i).file_name() {
                Some(n) if !n.is_empty() => n.to_string_lossy().into_owned(),
                _ => {
                    eprintln!("Extraction-Fehler: Raw-File Dateiname konnte nicht extrahiert werden: Hashfallback");

                    let mut hasher = DefaultHasher::new();

                    std::hash::Hash::hash(&i, &mut hasher);

                    format!("fallback_{:x}", std::hash::Hasher::finish(&hasher))
                }
            };

            let content = match fs::read(&i) {
                Ok(bytes) => bytes,
                Err(err) => {
                    eprintln!(
                        "Extraction-Fehler: Raw-File Dateiinhalte '{:#?}' konnte nicht extrahiert werden: {}\n Überspringe Datei",
                        i, err
                    );

                    continue;
                }
            };

            match from_utf8(&content) {
                Ok(string) => {
                    raw.push(CreateRaw {
                        name,
                        path,
                        content: string.into(),
                        readable: true,
                    });
                }
                Err(_) => {
                    raw.push(CreateRaw {
                        name,
                        path,
                        content,
                        readable: false,
                    });
                }
            }
        }

        Ok(raw)
    }

    pub async fn extract_packages(&mut self) -> Result<Vec<CreatePackage>, ExtractError> {
        let mut inputs: Vec<CreatePackage> = Vec::new();

        let flake_path =
            self.prolyxena.fsnodes.search_file("flake.nix").map_err(|e| ExtractError::ProlyxenaSearch {
                e,
            })?;

        check_single(&flake_path)?;

        let flake = self.prolyxena.search_tree(&flake_path[0]).map_err(|e| ExtractError::ProlyxenaSearch {
            e,
        })?;

        let flake = flake.query_exact_mut(&["inputs"]);

        check_single(&flake)?;

        let Some(NixValue::AttrSet(map)) = flake.first() else {
            return Err(ExtractError::ExtractElement {
                element: String::from("inputs from flake"),
            });
        };

        for (name, content) in map {
            let mut follows = Vec::new();

            let NixValue::AttrSet(fields) = content else {
                return Err(ExtractError::ExtractElement {
                    element: format!("inputs.{name} (Attributset erwartet)"),
                });
            };

            let Some(NixValue::Str(url)) = fields.get("url") else {
                return Err(ExtractError::ExtractElement {
                    element: format!("inputs.{name}.url (String erwartet)"),
                });
            };

            let has_flake = match fields.get("flake") {
                None => true,
                Some(NixValue::Bool(value)) => *value,
                Some(_) => {
                    return Err(ExtractError::ExtractElement {
                        element: format!("inputs.{name}.flake (Bool erwartet)"),
                    });
                }
            };

            if let Some(map) = fields.get("inputs") {
                follows.push(serde_json::json!(map));
            }

            inputs.push(CreatePackage {
                name: name.to_string(),
                url: url.to_string(),
                flake: has_flake,
                follows,
            });
        }

        Ok(inputs)
    }

    fn is_hidden(entry: &DirEntry) -> bool {
        entry
            .file_name()
            .to_str()
            .map(|e| e.starts_with('.') || e.ends_with(".nix") || e.ends_with(".lock"))
            .unwrap_or(false)
    }

    pub(crate) async fn extract_files_rec(dir: String) -> Result<Vec<PathBuf>, ExtractError> {
        let files = spawn_blocking(move || {
            WalkDir::new(dir)
                .into_iter()
                .filter_entry(|e| !Self::is_hidden(e))
                .filter_map(|e| e.ok())
                .filter(|e| e.file_type().is_file())
                .map(|e| e.into_path())
                .collect()
        })
        .await
        .map_err(|e| ExtractError::ExtractFiles {
            e: e.to_string(),
        })?;

        Ok(files)
    }
}

pub(crate) fn check_single<T>(list: &[T]) -> Result<(), ExtractError> {
    match list.len() {
        0 => Err(ExtractError::Single {
            anzahl: 0,
        }),
        1 => Ok(()),
        _ => Err(ExtractError::Single {
            anzahl: list.len(),
        }),
    }
}

#[cfg(test)]

mod tests {

    use prolyxena::engine::generator::generate::Modify;

    use super::*;

    fn tree(entries: &[(&str, &str)]) -> FsData {
        let mut data = FsData::new("");

        for &(path, expression) in entries {
            data.generate_file(path, expression).unwrap();
        }

        data
    }

    #[test]

    fn exactly_one_match_is_required() {
        assert!(check_single::<i32>(&[]).is_err());

        assert!(check_single(&[1]).is_ok());

        assert!(check_single(&[1, 2]).is_err());
    }

    #[tokio::test]

    async fn profiles_keep_their_name_category_and_options() {
        let mut data = tree(&[
            ("profiles/common.nix", "{ enabled = true; }"),
            ("profiles/apps/editor.nix", "{ enabled = false; }"),
        ]);

        let mut profiles = Nixtractor::new(&mut data).await.extract_profiles().await.unwrap();

        profiles.sort_by(|a, b| a.name.cmp(&b.name));

        assert_eq!(profiles.len(), 2);

        assert_eq!((&*profiles[0].name, &*profiles[0].dir), ("common", "base"));

        assert_eq!((&*profiles[1].name, &*profiles[1].dir), ("editor", "apps"));

        for (profile, path) in profiles.iter().zip(["profiles/common.nix", "profiles/apps/editor.nix"]) {
            assert_eq!(profile.options, vec![serde_json::json!(data.search_tree(path).unwrap())]);
        }
    }

    #[tokio::test]

    async fn modules_keep_nested_categories_and_skip_defaults() {
        let mut data = tree(&[
            ("modules/default.nix", "{}"),
            ("modules/apps/default.nix", "{}"),
            ("modules/apps/editor.nix", "{ options = { xanterella = { enabled = true; }; }; }"),
            ("modules/apps/media/default.nix", "{}"),
            ("modules/apps/media/player.nix", "{}"),
        ]);

        let mut modules = Nixtractor::new(&mut data).await.extract_modules().await.unwrap();

        modules.sort_by(|a, b| a.name.cmp(&b.name));

        assert_eq!(modules.len(), 2);

        assert_eq!((&*modules[0].name, &*modules[0].category), ("editor", "apps"));

        assert_eq!((&*modules[1].name, &*modules[1].category), ("player", "apps/media"));

        assert_eq!(modules[0].options.len(), 1);

        assert!(modules[1].options.is_empty());
    }

    #[tokio::test]

    async fn templates_exclude_generated_host_definitions() {
        let mut data = tree(&[
            ("flake.nix", "{}"),
            ("flake-modules/packages.nix", "{}"),
            ("flake-modules/hosts.nix", "{}"),
            ("flake-modules/colmena-hosts.nix", "{}"),
        ]);

        let templates = Nixtractor::new(&mut data).await.extract_templates().await.unwrap();

        let paths: Vec<_> = templates.iter().map(|item| item.path.as_str()).collect();

        assert_eq!(paths, ["flake.nix", "flake-modules/packages.nix"]);
    }

    #[tokio::test]

    async fn hosts_resolve_native_configuration_and_colmena_fallback() {
        let mut data = tree(&[
            ("hosts/native/configuration.nix", "{ imports = [ ./common.nix ]; }"),
            ("hosts/native/hardware-configuration.nix", "{}"),
            ("hosts/worker/configuration.nix", "{}"),
            ("profiles/apps/native.nix", "{ config = { xanterella = { enabled = true; }; }; }"),
            (
                "flake-modules/hosts.nix",
                r#"{ flake = { nixosConfigurations = { native = {
                system = "aarch64-linux"; modules = [ ./native.nix ]; }; }; }; }"#,
            ),
            (
                "flake-modules/colmena-hosts.nix",
                "{ native = { deployment = { buildOnTarget = false; }; };
                worker = { imports = [ ./worker.nix ]; deployment = { buildOnTarget = true; }; }; }",
            ),
        ]);

        let mut hosts = Nixtractor::new(&mut data).await.extract_hosts().await.unwrap();

        hosts.sort_by(|a, b| a.hostname.cmp(&b.hostname));

        assert_eq!(hosts.len(), 2);

        let native = &hosts[0];

        assert_eq!((&*native.hostname, &*native.system), ("native", "aarch64-linux"));

        assert!(!native.remote_deploy);

        assert_eq!(native.hardware.len(), 1);

        assert_eq!(native.profiles.len(), 1);

        assert_eq!(native.options.len(), 1);

        let worker = &hosts[1];

        assert_eq!((&*worker.hostname, &*worker.system), ("worker", "x86_64-linux"));

        assert!(worker.remote_deploy);

        assert_eq!(worker.imports.len(), 1);

        assert!(worker.hardware.is_empty());
    }
}
