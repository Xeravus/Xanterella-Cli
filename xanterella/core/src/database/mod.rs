pub mod db;
pub mod generation;
pub mod hosts;
pub mod modules;
pub mod packages;
pub mod profiles;
pub mod raw;
pub mod templates;

use crate::database::db::Database;

fn validated_hash<T: serde::Serialize + crate::prolyxena::CheckValidity>(value: &T) -> Result<String, db::DBError> {
    value.check_nix().map_err(db::DBError::Invalid)?;

    let bytes = serde_json::to_vec(value).map_err(|e| sqlx::Error::Encode(Box::new(e)))?;

    Ok(crate::hashing::content_hash(&bytes))
}

#[cfg(test)]

mod tests_utils {

    use sqlx::sqlite::SqlitePoolOptions;

    use super::*;

    pub async fn setup_test_db() -> Database {
        let pool =
            SqlitePoolOptions::new().connect("sqlite::memory:").await.expect("Konnte In-Memory-DB nicht erstellen");

        sqlx::migrate!("../migrations").run(&pool).await.expect("Migration fehlgeschlagen");

        Database {
            pool,
        }
    }
}

#[cfg(test)]

mod save_hash_tests {

    use serde_json::json;

    use super::tests_utils::setup_test_db;
    use crate::{
        hashing::content_hash,
        prolyxena::{CreateHost, CreateModul, CreatePackage, CreateProfile, CreateTemplate},
    };

    #[tokio::test]

    async fn save_hash_updates_only_the_expected_revision() {
        let db = setup_test_db().await;

        macro_rules! check_save {
            ($ty:ty, $add:ident, $get:ident, $save:ident, $field:ident, $input:expr) => {{
                let mut input: $ty = serde_json::from_value($input).unwrap();
                db.$add(&input).await.unwrap();
                let original = db.$get("example").await.unwrap().unwrap();
                input.$field.push(json!({"Bool": true}));
                let hash = db.$save(original.id, original.hash.as_deref(), &input).await.unwrap().unwrap();
                assert_eq!(hash, content_hash(&serde_json::to_vec(&input).unwrap()));

                input.$field.clear();
                assert!(db.$save(original.id, original.hash.as_deref(), &input).await.unwrap().is_none());
                let saved = db.$get("example").await.unwrap().unwrap();
                assert_eq!(saved.hash, Some(hash));
                assert_eq!(saved.$field.0, vec![json!({"Bool": true})]);
            }};
        }

        check_save!(
            CreateHost,
            add_host,
            get_host,
            save_host_hash,
            hardware,
            json!({
                "hostname":"example", "ip":"127.0.0.1", "system":"x86_64-linux", "remote_deploy":false,
                "profiles":[], "hardware":[], "options":[], "config":[], "imports":[]
            })
        );

        check_save!(
            CreateModul,
            add_modul,
            get_modul,
            save_modul_hash,
            config,
            json!({
                "name":"example", "desc":"description", "category":"apps", "config":[], "options":[]
            })
        );

        check_save!(
            CreateProfile,
            add_profile,
            get_profile,
            save_profile_hash,
            options,
            json!({
                "name":"example", "dir":"apps", "options":[]
            })
        );

        check_save!(
            CreatePackage,
            add_package,
            get_package,
            save_package_hash,
            follows,
            json!({
                "name":"example", "url":"path:./example", "flake":true, "follows":[]
            })
        );

        check_save!(
            CreateTemplate,
            add_template,
            get_template,
            save_template_hash,
            config,
            json!({
                "name":"example", "path":"example.nix", "config":[]
            })
        );
    }
}
