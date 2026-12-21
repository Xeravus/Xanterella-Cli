use std::{collections::hash_map::DefaultHasher, fmt::Write, fs, path::PathBuf, str::from_utf8};

use prolyxena::engine::{
    core::NixValue,
    formater::core::Format,
    generator::query::{Query, SearchContent, SearchObjekt},
    lexer::vfs::*,
};
use serde::*;
use serde_json::Value;
use tokio::task::spawn_blocking;
use walkdir::{DirEntry, WalkDir};

use crate::database::db::{DBHost, DBModul, DBProfile, DBRaw, DBTemplate};

pub struct Nixtractor<'a> {
    pub prolyxena: &'a mut FsData,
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
    pub async fn extract_hosts(&mut self) -> Result<Vec<CreateHost>, String> {
        let mut hosts: Vec<CreateHost> = Vec::new();
        let mut conf_file_path = String::with_capacity(128);

        let dir_host = self.prolyxena.fsnodes.search_dir("hosts")?;
        check_single(&dir_host)?;

        let app_files = self.list_hosts_apps_files()?;
        let files_of_hosts = self.prolyxena.fsnodes.dir_list_files(&dir_host[0])?;
        if files_of_hosts.is_empty() {
            return Err("Query-Fehler: Keine Dateien im Hosts Ordner".to_string());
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
            write!(&mut conf_file_path, "hosts/{}/configuration.nix", host_name).unwrap();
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
            write!(&mut conf_file_path, "hosts/{}/hardware-configuration.nix", host_name).unwrap();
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

            let flake_dir = self.prolyxena.fsnodes.search_dir("flake-modules")?;
            check_single(&flake_dir)?;

            conf_file_path.clear();
            write!(&mut conf_file_path, "{}/hosts.nix", flake_dir[0]).unwrap();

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
                write!(&mut conf_file_path, "{}/colmena-hosts.nix", flake_dir[0]).unwrap();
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
            write!(&mut conf_file_path, "{}/colmena-hosts.nix", flake_dir[0]).unwrap();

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

    fn list_hosts_apps_files(&mut self) -> Result<Vec<String>, String> {
        let mut dir = self.prolyxena.fsnodes.search_dir("apps")?;
        dir.retain(|f| f.contains("profiles"));

        let path;
        if let Some(first) = dir.first() {
            if first.is_empty() {
                return Err("Extracting Profiles: Keine Dateien in profiles/apps/ gefunden".to_string());
            }
            path = first;
        } else {
            return Err("Extracting Profiles: Konnte das erste Element nicht extrahieren".to_string());
        }
        self.prolyxena.fsnodes.dir_list_files(path)
    }

    pub async fn extract_profiles(&mut self) -> Result<Vec<CreateProfile>, String> {
        let mut profiles: Vec<CreateProfile> = Vec::new();

        let dir_profiles = self.prolyxena.fsnodes.search_dir("profiles")?;
        check_single(&dir_profiles)?;

        let profiles_files = self.prolyxena.fsnodes.dir_list_files(&dir_profiles[0])?;
        if profiles_files.is_empty() {
            return Err("Query-Fehler: Keine Dateien im Profile Ordner".to_string());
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
                    None => return Err(
                        "Query-Fehler: Datei hat keine gültige Dateiendung(konnte nicht angemessen entfernt werden)"
                            .to_string(),
                    ),
                };
                let profile_file = self.prolyxena.search_tree(&i)?;
                options.push(serde_json::json!(profile_file));
                profiles.push(CreateProfile {
                    name: name.to_string(),
                    dir: String::from("base"),
                    options,
                });
            } else {
                let mut files_with_full_name_inner = Vec::new();
                let files_depth = self.prolyxena.fsnodes.dir_list_files(&i)?;

                for j in files_depth {
                    files_with_full_name_inner.push(format!("{}/{}", i, j));
                }

                for j in files_with_full_name_inner {
                    let mut options = Vec::new();
                    let dir = i
                        .split('/')
                        .next_back()
                        .expect("Query-Fehler: Konnte die Kategory des Modules nicht extrahieren");

                    let name = match j.split('/').next_back() {
                        Some(p) => p.trim_end_matches(".nix"),
                        None => return Err("Query-Fehler: Datei hat keine gültige Dateiendung(konnte nicht angemessen entfernt werden)".to_string()),
                    };
                    let profile_file = self.prolyxena.search_tree(&j)?;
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

    pub async fn extract_modules(&mut self) -> Result<Vec<CreateModul>, String> {
        let mut modules: Vec<CreateModul> = Vec::new();

        let main_dir = self.prolyxena.fsnodes.search_dir("modules")?;
        check_single(&main_dir)?;

        let dirs = self.prolyxena.fsnodes.dir_list_files(&main_dir[0])?;
        if dirs.is_empty() {
            return Err("Query-Fehler: Keine Dateien/Ordner im Modul Ordner".to_string());
        }

        for i in dirs {
            let full_dir_name = format!("modules/{}", i);

            let files = if !i.ends_with(".nix") {
                self.prolyxena.fsnodes.dir_list_files(&full_dir_name)?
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
                        None => return Err("Query-Fehler: Datei hat keine gültige Dateiendung(konnte nicht angemessen entfernt werden)".to_string()),
                    };
                    let modul_file = self.prolyxena.search_tree(&file_name)?;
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
                    let files_depth = self.prolyxena.fsnodes.dir_list_files(&file_name)?;
                    for k in files_depth {
                        if k.contains("default.nix") {
                            continue;
                        }
                        let category = format!("{}/{}", i, j);
                        let mut options = Vec::new();
                        let mut config = Vec::new();
                        let name = match k.split('/').next_back() {
                            Some(p) => p.trim_end_matches(".nix"),
                            None => return Err("Query-Fehler: Datei hat keine gültige Dateiendung(konnte nicht angemessen entfernt werden)".to_string()),
                        };
                        let file_name_inner = format!("{}/{}", file_name, k);
                        let modul_file = self.prolyxena.search_tree(&file_name_inner)?;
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

    pub async fn extract_templates(&mut self) -> Result<Vec<CreateTemplate>, String> {
        let mut templates: Vec<CreateTemplate> = Vec::new();

        let flake_path = self.prolyxena.fsnodes.search_file("flake.nix")?;
        check_single(&flake_path)?;
        let flake = self.prolyxena.search_tree(&flake_path[0])?;
        templates.push(CreateTemplate {
            name: "flake.nix".to_string(),
            path: flake_path[0].to_string(),
            config: vec![serde_json::json!(flake)],
        });

        let flake_dir = self.prolyxena.fsnodes.search_dir("flake-modules")?;
        check_single(&flake_dir)?;
        let mut flake_parts = self.prolyxena.fsnodes.dir_list_files(&flake_dir[0])?;
        if flake_parts.is_empty() {
            return Err("Query-Fehler: Keine flake-parts(dateien im \"flake-modules\" Ordner".to_string());
        }
        flake_parts.retain(|f| !f.contains("host"));
        for i in flake_parts {
            let path = format!("flake-modules/{}", i);
            let template_file = self.prolyxena.search_tree(&path)?;
            templates.push(CreateTemplate {
                name: i.to_string(),
                path,
                config: vec![serde_json::json!(template_file)],
            });
        }

        Ok(templates)
    }

    pub async fn extract_raw(&mut self) -> Result<Vec<CreateRaw>, String> {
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

    fn is_hidden(entry: &DirEntry) -> bool {
        entry
            .file_name()
            .to_str()
            .map(|e| e.starts_with('.') || e.ends_with(".nix") || e.ends_with(".lock"))
            .unwrap_or(false)
    }

    pub(crate) async fn extract_files_rec(dir: String) -> Result<Vec<PathBuf>, String> {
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
        .map_err(|err| err.to_string())?;
        Ok(files)
    }
}

pub(crate) fn check_single<T>(list: &[T]) -> Result<(), String> {
    match list.len() {
        0 => Err("Query-Fehler: Kein Pfad/Option gefunden".to_string()),
        1 => Ok(()),
        _ => Err("Query-Fehler: Zu viele Pfade/Optionen gefunden".to_string()),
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
