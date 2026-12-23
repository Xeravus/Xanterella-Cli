use std::{
    collections::BTreeMap,
    fmt::Write,
    fs,
    fs::create_dir_all,
    io::Error,
    path::{Path, PathBuf},
};

use indexmap::IndexMap;
use prolyxena::engine::{core::NixValue, formater::core::Format, generator::generate::Modify, lexer::vfs::FsData};
use thiserror::Error;

use crate::{
    Xanterella,
    database::db::{DBHost, DBModul, DBPackage, DBProfile, DBRaw, DBTemplate},
    xanterella::CommandRunner,
};

pub trait NixValuesExtract {
    fn format_nix_values(&self) -> Result<String, String>;
}

impl NixValuesExtract for [serde_json::Value] {
    fn format_nix_values(&self) -> Result<String, String> {
        Ok(self
            .iter()
            .map(|val| {
                if let Ok(nix_ast) = serde_json::from_value::<NixValue>(val.clone()) {
                    return Ok(nix_ast.format_nix(0));
                }

                if let Ok(map) = serde_json::from_value::<indexmap::IndexMap<String, NixValue>>(val.clone()) {
                    return Ok(NixValue::AttrSet(map).format_nix(0));
                }

                return Err(format!("Deserialisierungs-Fehler beim Lesen. \n Ursprüngliches JSON: {}", val));
            })
            .collect::<Result<Vec<String>, String>>()?
            .join("\n"))
    }
}

#[derive(Debug, Error)]

pub enum GenerateError {
    #[error("DB-Fehler: Database request fehlgeschlagen: {0}")]
    Request(#[from] sqlx::Error),

    #[error("IO-Fehler: {e}")]
    IOError { e: String },

    #[error("Write! ist fehlgeschlagen. Versuche es erneut: {e}")]
    Write { e: String },

    #[error("Generation-Fehler: Konnte '{file}' nicht erstellen: {e}")]
    Generation { file: String, e: String },

    #[error("Serializierungs-Fehler: Konnte JSON nicht in Nix parsen: {e}")]
    Serialize { e: String },
}

pub async fn generate_hosts<C: CommandRunner>(
    xanterella: &Xanterella<C>,
    prolyxena: &mut FsData,
    hosts: Vec<DBHost>,
) -> Result<Vec<String>, GenerateError> {
    let mut temp = String::with_capacity(64);

    let mut hosts_to_generate = Vec::new();

    let (hosts_template, colmena_template) = xanterella.get_templates().map_err(|e| GenerateError::IOError {
        e: format!("{:#?}", e),
    })?;

    let mut hosts_string = hosts_template.start;

    let mut colmena_string = colmena_template.start;

    for data in hosts {
        let imports = data.imports.0.format_nix_values().map_err(|err| GenerateError::Serialize {
            e: format!("{:#?}", err),
        })?;

        temp.clear();

        write!(&mut temp, "hosts/{}/configuration.nix", data.hostname).map_err(|e| GenerateError::Write {
            e: e.to_string(),
        })?;

        prolyxena
            .generate_file(
                &temp,
                data.config.0.format_nix_values().map_err(|err| GenerateError::Serialize {
                    e: format!("{:#?}", err),
                })?,
            )
            .map_err(|e| GenerateError::Generation {
                file: temp.clone(),
                e: e.to_string(),
            })?;

        temp.clear();

        write!(&mut temp, "hosts/{}/hardware-configuration.nix", data.hostname).map_err(|e| GenerateError::Write {
            e: e.to_string(),
        })?;

        prolyxena
            .generate_file(
                &temp,
                data.hardware.0.format_nix_values().map_err(|err| GenerateError::Serialize {
                    e: format!("{:#?}", err),
                })?,
            )
            .map_err(|e| GenerateError::Generation {
                file: temp.clone(),
                e: e.to_string(),
            })?;

        temp.clear();

        if data.remote_deploy {
            write!(&mut temp, "{} = {{ deployment = {{ targetHost = null; allowLocalDeployment = true; buildOnTarget = true; }}; imports = [ {} ]; }};", data.hostname, imports).map_err(|e| {
            GenerateError::Write { e: e.to_string() }
            })?;
        } else {
            write!(&mut temp, "{} = {{ deployment = {{ targetHost = \"{}\"; targetUser = taruser; buildOnTarget = false; keys = commonSSHKeys; }}; imports = [ {} ]; }};", data.hostname, data.hostname, imports).map_err(|e| {
            GenerateError::Write { e: e.to_string() }
            })?;
        }

        colmena_string.push_str(&temp);

        temp.clear();

        write!(&mut temp, "{} = withSystem \"{}\" ({{ pkgs-new, pkgs-unstable, pkgs-bleeding}}: inputs.nixpkgs.lib.nixosSystem {{ system = \"{}\"; specialArgs = {{ inputs = inputs; pkgs-new = pkgs-new; pkgs-unstable = pkgs-unstable; pkgs-bleeding = pkgs-bleeding; }}; modules = [ {} ]; }});", data.hostname, data.system, data.system, imports).map_err(|e| {
            GenerateError::Write { e: e.to_string() }
        })?;

        hosts_string.push_str(&temp);

        hosts_to_generate.push(data.hostname);
    }

    colmena_string.push_str(&colmena_template.ending);

    hosts_string.push_str(&hosts_template.ending);

    prolyxena.generate_file("flake-modules/colmena-hosts.nix", colmena_string).map_err(|e| {
        GenerateError::Generation {
            file: String::from("colmena-hosts.nix"),
            e: e.to_string(),
        }
    })?;

    prolyxena.generate_file("flake-modules/hosts.nix", hosts_string).map_err(|e| GenerateError::Generation {
        file: String::from("hosts.nix"),
        e: e.to_string(),
    })?;

    Ok(hosts_to_generate)
}

pub async fn generate_profiles(prolyxena: &mut FsData, profiles: Vec<DBProfile>) -> Result<Vec<String>, GenerateError> {
    let mut temp = String::with_capacity(64);

    let mut profiles_to_generate = Vec::new();

    for data in profiles {
        temp.clear();

        if &data.dir == "base" {
            write!(&mut temp, "profiles/{}.nix", data.name).map_err(|e| GenerateError::Write {
                e: e.to_string(),
            })?;
        } else {
            write!(&mut temp, "profiles/{}/{}.nix", data.dir, data.name).map_err(|e| GenerateError::Write {
                e: e.to_string(),
            })?;
        }

        prolyxena
            .generate_file(
                &temp,
                data.options.0.format_nix_values().map_err(|err| GenerateError::Serialize {
                    e: format!("{:#?}", err),
                })?,
            )
            .map_err(|e| GenerateError::Generation {
                file: temp.to_string(),
                e,
            })?;

        profiles_to_generate.push(temp.clone());
    }

    Ok(profiles_to_generate)
}

pub async fn generate_modules(prolyxena: &mut FsData, modules: Vec<DBModul>) -> Result<Vec<String>, GenerateError> {
    let mut generated_paths = Vec::with_capacity(modules.len());

    let mut imports_by_category: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for data in modules {
        let path = if data.category.is_empty() {
            format!("modules/{}.nix", data.name)
        } else {
            format!("modules/{}/{}.nix", data.category, data.name)
        };

        prolyxena
            .generate_file(
                &path,
                data.config.0.format_nix_values().map_err(|err| GenerateError::Serialize {
                    e: format!("{:#?}", err),
                })?,
            )
            .map_err(|e| GenerateError::Generation {
                file: path.to_string(),
                e,
            })?;

        generated_paths.push(path);

        let imports = imports_by_category.entry(data.category).or_default();

        if !data.name.contains("secrets") {
            imports.push(format!("./{}.nix", data.name));
        }
    }

    let mut root_imports = Vec::new();

    for (category, imports) in imports_by_category {
        if category.is_empty() {
            root_imports.extend(imports);

            continue;
        }

        let path = format!("modules/{}/default.nix", category);

        let content = format!("{{ imports = [ {} ]; }}", imports.join(" "));

        prolyxena.generate_file(&path, content).map_err(|e| GenerateError::Generation {
            file: path.to_string(),
            e,
        })?;

        root_imports.push(format!("./{}", category));
    }

    let content = format!("{{ imports = [ {} ]; }}", root_imports.join(" "));

    prolyxena.generate_file("modules/default.nix", content).map_err(|e| GenerateError::Generation {
        file: "modules/default.nix".to_string(),
        e,
    })?;

    Ok(generated_paths)
}

pub async fn generate_templates(
    prolyxena: &mut FsData,
    templates: &mut Vec<DBTemplate>,
    packages: Vec<DBPackage>,
) -> Result<Vec<String>, GenerateError> {
    let mut templates_to_generate = Vec::new();

    if let Some(index) = templates.iter().position(|f| *f.name == *"flake.nix") {
        let old_flake = templates.remove(index);

        let new_flake = generate_flake(old_flake, packages).await?;

        templates.insert(index, new_flake);
    }

    for data in templates {
        prolyxena
            .generate_file(
                &data.path,
                data.config.0.format_nix_values().map_err(|err| GenerateError::Serialize {
                    e: format!("{:#?}", err),
                })?,
            )
            .map_err(|e| GenerateError::Generation {
                file: data.path.to_string(),
                e,
            })?;

        templates_to_generate.push(data.name.clone());
    }

    Ok(templates_to_generate)
}

pub async fn generate_flake(mut flake: DBTemplate, pkgs: Vec<DBPackage>) -> Result<DBTemplate, GenerateError> {
    let invalid = |e| GenerateError::Generation {
        file: flake.path.clone(),
        e,
    };

    let [json] = flake.config.0.as_mut_slice() else {
        return Err(invalid("Genau ein Nix-Baum für die Flake erwartet".into()));
    };

    let ast = serde_json::from_value(json.take()).map_err(|e| invalid(format!("Ungültiger Nix-Baum: {e}")))?;

    let NixValue::AttrSet(mut root) = ast else {
        return Err(invalid("Attributset an der Wurzel der Flake erwartet".into()));
    };

    let mut inputs = IndexMap::new();

    for package in pkgs {
        let mut fields = IndexMap::new();

        fields.insert("url".into(), NixValue::Str(package.url));

        fields.insert("flake".into(), NixValue::Bool(package.flake));

        // The extractor stores the entire nested inputs attribute set as one JSON value.
        let mut follows = package.follows.0.into_iter();

        if let Some(value) = follows.next() {
            let nested =
                serde_json::from_value(value).map_err(|e| invalid(format!("inputs.{}.inputs: {e}", package.name)))?;

            if !matches!(nested, NixValue::AttrSet(_)) || follows.next().is_some() {
                return Err(invalid(format!("Genau ein Attributset für inputs.{}.inputs erwartet", package.name)));
            }

            fields.insert("inputs".into(), nested);
        }

        inputs.insert(package.name, NixValue::AttrSet(fields));
    }

    // A template can use dotted assignments such as inputs.nixpkgs.url.
    root.retain(|key, _| !key.starts_with("inputs."));

    root.insert("inputs".into(), NixValue::AttrSet(inputs));

    *json = serde_json::to_value(NixValue::AttrSet(root)).map_err(|e| invalid(e.to_string()))?;

    Ok(flake)
}

pub async fn generate_raw<P: AsRef<Path>>(raw: Vec<DBRaw>, base_dir: P) -> Result<Vec<String>, GenerateError> {
    let mut raws_to_generate = Vec::new();

    for i in raw {
        let path = raw_output_path(base_dir.as_ref(), Path::new(&i.path)).map_err(|err| GenerateError::IOError {
            e: format!("{}: {err}", i.path),
        })?;

        if let Some(parent) = path.parent()
            && let Err(err) = create_dir_all(parent)
        {
            return Err(GenerateError::IOError {
                e: format!("{}: {err}", parent.display()),
            });
        }

        if let Err(err) = fs::write(&path, &i.content) {
            return Err(GenerateError::IOError {
                e: format!("{}: {err}", path.display()),
            });
        }

        raws_to_generate.push(i.path);
    }

    Ok(raws_to_generate)
}

fn raw_output_path(base: &Path, relative: &Path) -> std::io::Result<PathBuf> {
    use std::{io::ErrorKind, path::Component};

    let mut path = base.to_path_buf();

    for component in relative.components() {
        match component {
            Component::CurDir => continue,
            Component::Normal(name) if name != ".git" => path.push(name),
            _ => return Err(Error::new(ErrorKind::InvalidInput, "expected a relative project path")),
        }

        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_symlink() => {
                return Err(Error::new(ErrorKind::InvalidInput, "symlink in raw path"));
            }
            Err(err) if err.kind() != ErrorKind::NotFound => return Err(err),
            _ => {}
        }
    }

    if path == base {
        return Err(Error::new(ErrorKind::InvalidInput, "missing file name"));
    }

    Ok(path)
}

#[cfg(test)]

mod module_generation_tests {

    use prolyxena::engine::{core::NixValue, generator::query::SearchContent};

    use super::*;

    fn assert_imports(tree: &mut FsData, file: &str, paths: &[&str]) {
        let NixValue::AttrSet(attrs) = tree.search_tree(file).unwrap() else {
            panic!("expected an attribute set in {file}");
        };

        let expected = paths.iter().map(|path| NixValue::Path(path.to_string())).collect();

        assert_eq!(attrs.get("imports"), Some(&NixValue::List(expected)), "{file}");
    }

    #[tokio::test]

    async fn keeps_module_imports_relative_to_each_default_file() {
        let entries = [
            ("desktop", "audio"),
            ("", "common"),
            ("base", "shell"),
            ("desktop", "editor"),
            ("desktop", "secrets"),
            ("server/mail", "smtp"),
        ];

        let modules = entries
            .into_iter()
            .map(|(category, name)| DBModul {
                id: 0,
                hash: None,
                name: name.into(),
                desc: String::new(),
                category: category.into(),
                options: sqlx::types::Json(vec![]),
                config: sqlx::types::Json(vec![serde_json::json!({"AttrSet": {}})]),
            })
            .collect();

        let mut tree = FsData::new("");

        let paths = generate_modules(&mut tree, modules).await.unwrap();

        assert_eq!(
            paths,
            [
                "modules/desktop/audio.nix",
                "modules/common.nix",
                "modules/base/shell.nix",
                "modules/desktop/editor.nix",
                "modules/desktop/secrets.nix",
                "modules/server/mail/smtp.nix"
            ]
        );

        for path in paths {
            tree.search_tree(&path).unwrap();
        }

        assert_imports(&mut tree, "modules/default.nix", &["./common.nix", "./base", "./desktop", "./server/mail"]);

        assert_imports(&mut tree, "modules/base/default.nix", &["./shell.nix"]);

        assert_imports(&mut tree, "modules/desktop/default.nix", &["./audio.nix", "./editor.nix"]);

        assert_imports(&mut tree, "modules/server/mail/default.nix", &["./smtp.nix"]);
    }

    #[tokio::test]

    async fn empty_module_list_still_generates_root_default() {
        let mut tree = FsData::new("");

        assert!(generate_modules(&mut tree, Vec::<DBModul>::new()).await.unwrap().is_empty());

        assert_imports(&mut tree, "modules/default.nix", &[]);
    }
}

#[cfg(test)]

mod generation_output_tests {

    use prolyxena::engine::generator::query::{Query, SearchContent};

    use super::*;

    #[tokio::test]

    async fn colmena_includes_both_deployment_modes() {
        let hosts = [("local", true), ("remote", false)].map(|(name, remote_deploy)| DBHost {
            id: 0,
            hash: None,
            hostname: name.into(),
            remote_deploy,
            ip: String::new(),
            system: "x86_64-linux".into(),
            profiles: sqlx::types::Json(vec![]),
            hardware: sqlx::types::Json(vec![serde_json::json!({"AttrSet": {}})]),
            options: sqlx::types::Json(vec![]),
            config: sqlx::types::Json(vec![serde_json::json!({"AttrSet": {}})]),
            imports: sqlx::types::Json(vec![]),
        });

        let mut tree = FsData::new("");

        {
            let templates = tempfile::tempdir().unwrap();

            let paths = crate::config::AppPaths {
                config_file: PathBuf::new(),
                template_dir: Some(templates.path().to_owned()),
                database_url: String::new(),
            };

            let app = Xanterella::new(crate::xanterella::RealCommandRunner, crate::xanterella::Device::Server, paths);

            generate_hosts(&app, &mut tree, Vec::from(hosts)).await
        }
        .unwrap();

        let colmena = tree.search_tree("flake-modules/colmena-hosts.nix").unwrap();

        for host in ["local", "remote"] {
            assert_eq!(colmena.query_exact_mut(&[host, "deployment", "targetHost"]).len(), 1, "{host}");
        }
    }

    #[test]

    fn raw_paths_stay_in_private_staging_tree() {
        let dir = tempfile::tempdir().unwrap();

        let base = dir.path();

        assert_eq!(raw_output_path(base, Path::new("assets/icon.bin")).unwrap(), base.join("assets/icon.bin"));

        for invalid in ["", ".", "../other", "assets/../../other", "/absolute", ".git/config"] {
            assert!(raw_output_path(base, Path::new(invalid)).is_err(), "{invalid}");
        }

        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(base, base.join("link")).unwrap();

            assert!(raw_output_path(base, Path::new("link/file")).is_err());

            assert!(raw_output_path(base, Path::new("link")).is_err());
        }
    }
}

#[cfg(test)]

mod flake_tests {

    use serde_json::json;
    use sqlx::types::Json;

    use super::*;

    fn template(config: Vec<serde_json::Value>) -> DBTemplate {
        DBTemplate {
            id: 1,
            name: "flake.nix".into(),
            path: "flake.nix".into(),
            config: Json(config),
            hash: None,
        }
    }

    fn package(name: &str, flake: bool, follows: Vec<serde_json::Value>) -> DBPackage {
        DBPackage {
            id: 2,
            name: name.into(),
            url: format!("path:./{name}"),
            flake,
            hash: None,
            follows: Json(follows),
        }
    }

    #[tokio::test]

    async fn replaces_inputs_and_preserves_outputs_and_follows() {
        let outputs = json!({"AttrSet": {}});

        let flake = template(vec![json!({"AttrSet": {
            "inputs": {"AttrSet": {"old": {"Str": "unused"}}},
            "inputs.other.url": {"Str": "unused"},
            "outputs": outputs
        }})]);

        let nested = json!({"AttrSet": {"nixpkgs": {"AttrSet": {"follows": {"Str": "nixpkgs"}}}}});

        let pkg = package("example", false, vec![nested.clone()]);

        let result = generate_flake(flake, vec![pkg]).await.unwrap();

        assert_eq!(
            result.config.0,
            vec![json!({"AttrSet": {
                "outputs": outputs,
                "inputs": {"AttrSet": {"example": {"AttrSet": {
                    "url": {"Str": "path:./example"}, "flake": {"Bool": false}, "inputs": nested
                }}}}
            }})]
        );
    }

    #[tokio::test]

    async fn empty_package_list_clears_inputs_and_keeps_unrelated_attributes() {
        let flake = template(vec![json!({"AttrSet": {
            "inputs.old.url": {"Str": "unused"},
            "inputs": {"AttrSet": {"other": {"AttrSet": {}}}},
            "inputsExtra": {"Int": 42}
        }})]);

        let result = generate_flake(flake, vec![]).await.unwrap();

        assert_eq!(
            result.config.0,
            vec![json!({"AttrSet": {
                "inputs": {"AttrSet": {}}, "inputsExtra": {"Int": 42}
            }})]
        );
    }

    #[tokio::test]

    async fn adds_inputs_to_template_without_inputs() {
        let packages = vec![package("stable", true, vec![]), package("source", false, vec![])];

        let result = generate_flake(template(vec![json!({"AttrSet": {}})]), packages).await.unwrap();

        assert_eq!(
            result.config.0,
            vec![json!({"AttrSet": {"inputs": {"AttrSet": {
                "stable": {"AttrSet": {"url": {"Str": "path:./stable"}, "flake": {"Bool": true}}},
                "source": {"AttrSet": {"url": {"Str": "path:./source"}, "flake": {"Bool": false}}}
            }}}})]
        );
    }

    #[tokio::test]

    async fn rejects_invalid_template_trees() {
        let tree = json!({"AttrSet": {}});

        for (config, reason) in [
            (vec![], "Genau ein Nix-Baum"),
            (vec![tree.clone(), tree], "Genau ein Nix-Baum"),
            (vec![json!({"unknown": 1})], "Ungültiger Nix-Baum"),
            (vec![json!({"Str": "valid Nix, wrong root"})], "Attributset an der Wurzel"),
        ] {
            let error = generate_flake(template(config), vec![]).await.unwrap_err();

            assert!(
                matches!(&error, GenerateError::Generation { file, e }
                if file == "flake.nix" && e.contains(reason)),
                "{error}"
            );
        }
    }

    #[tokio::test]

    async fn invalid_follows_identifies_the_package() {
        let nested = json!({"AttrSet": {}});

        for follows in [
            vec![json!({"unknown": 1})],
            vec![json!({"Bool": true})],
            vec![nested.clone(), nested],
        ] {
            let flake = template(vec![json!({"AttrSet": {}})]);

            let error = generate_flake(flake, vec![package("broken", true, follows)]).await.unwrap_err();

            assert!(
                matches!(&error, GenerateError::Generation { file, e }
                if file == "flake.nix" && e.contains("inputs.broken.inputs")),
                "{error}"
            );
        }
    }
}
