use serde_json::Value;
use sqlx::types::Json;

use crate::{
    database::db::{DBError, DBHost, Database, compare_hash},
    hashing::{ImportOutcome, content_hash},
    prolyxena::{CheckValidity, CreateHost},
};

impl Database {
    pub async fn add_host(&self, host: &CreateHost) -> Result<(), DBError> {
        let hash = content_hash(&serde_json::to_vec(&host).unwrap());

        host.check_nix().map_err(DBError::Invalid)?;

        let json_profiles = Json(&host.profiles);

        let json_hardware = Json(&host.hardware);

        let json_options = Json(&host.options);

        let json_config = Json(&host.config);

        let json_imports = Json(&host.imports);

        sqlx::query!(
            r#"
            INSERT INTO hosts (
                hostname,
                ip,
                system,
                remote_deploy,
                profiles,
                hardware,
                options,
                config,
                imports,
                hash
            )
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
            host.hostname,
            host.ip,
            host.system,
            host.remote_deploy,
            json_profiles,
            json_hardware,
            json_options,
            json_config,
            json_imports,
            hash
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn update_host(&self, host: &CreateHost) -> Result<(), DBError> {
        let hash = content_hash(&serde_json::to_vec(&host).unwrap());

        host.check_nix().map_err(DBError::Invalid)?;

        let json_profiles = Json(&host.profiles);

        let json_hardware = Json(&host.hardware);

        let json_options = Json(&host.options);

        let json_config = Json(&host.config);

        let json_imports = Json(&host.imports);

        sqlx::query!(
            r#"
            UPDATE hosts 
            SET
                hostname = ?,
                ip = ?,
                system = ?,
                remote_deploy = ?,
                profiles = ?,
                hardware = ?,
                options = ?,
                config = ?,
                imports = ?,
                hash = ?
            WHERE hostname = ?;
            "#,
            host.hostname,
            host.ip,
            host.system,
            host.remote_deploy,
            json_profiles,
            json_hardware,
            json_options,
            json_config,
            json_imports,
            hash,
            host.hostname
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn save_host_hash(
        &self,
        id: i64,
        base_hash: Option<&str>,
        host: &CreateHost,
    ) -> Result<Option<String>, DBError> {
        let hash = super::validated_hash(host)?;

        let result = sqlx::query(
            "UPDATE hosts
             SET hostname = ?, ip = ?, system = ?, remote_deploy = ?, profiles = ?, hardware = ?, options = ?, config = ?, imports = ?, hash = ?
             WHERE id = ? AND hash IS ?",
        )
        .bind(&host.hostname)
        .bind(&host.ip)
        .bind(&host.system)
        .bind(host.remote_deploy)
        .bind(Json(&host.profiles))
        .bind(Json(&host.hardware))
        .bind(Json(&host.options))
        .bind(Json(&host.config))
        .bind(Json(&host.imports))
        .bind(&hash)
        .bind(id)
        .bind(base_hash)
        .execute(&self.pool)
        .await?;

        Ok((result.rows_affected() == 1).then_some(hash))
    }

    pub async fn import_host(&self, host: &CreateHost) -> Result<(), DBError> {
        let hash = content_hash(&serde_json::to_vec(&host).unwrap());

        let db_host = self.get_host(&host.hostname).await?;

        match compare_hash(db_host.as_ref(), &hash) {
            ImportOutcome::Created => {
                self.add_host(host).await?;

                Ok(())
            }
            ImportOutcome::Updated => self.update_host(host).await,
            ImportOutcome::Unchanged => Ok(()),
        }
    }

    pub async fn host_compare_hash(&self, hostname: &str, hash: &str) -> Result<ImportOutcome, DBError> {
        let host = self.get_host(hostname).await?;

        Ok(compare_hash(host.as_ref(), hash))
    }

    pub async fn delete_host(&self, hostname: &str) -> Result<u64, DBError> {
        let result = sqlx::query!("DELETE FROM hosts WHERE hostname = ?", hostname).execute(&self.pool).await?;

        Ok(result.rows_affected())
    }

    pub async fn get_host(&self, hostname: &str) -> Result<Option<DBHost>, DBError> {
        let host = sqlx::query_as!(
            DBHost,
            r#"
            SELECT
                id as 'id!',
                hostname,
                ip,
                system,
                remote_deploy,
                profiles as 'profiles: Json<Vec<Value>>',
                hardware as 'hardware: Json<Vec<Value>>',
                options as 'options: Json<Vec<Value>>',
                config as 'config: Json<Vec<Value>>',
                imports as 'imports: Json<Vec<Value>>',
                hash
            FROM hosts
            WHERE hostname = ?
            "#,
            hostname
        )
        .fetch_optional(&self.pool)
        .await?;

        Ok(host)
    }

    pub async fn list_hosts(&self) -> Result<Vec<DBHost>, DBError> {
        let hosts = sqlx::query_as!(
            DBHost,
            r#"
            SELECT
                id as 'id!',
                hostname,
                ip,
                system,
                remote_deploy,
                profiles as 'profiles: Json<Vec<Value>>',
                hardware as 'hardware: Json<Vec<Value>>',
                options as 'options: Json<Vec<Value>>',
                config as 'config: Json<Vec<Value>>',
                imports as 'imports: Json<Vec<Value>>',
                hash
            FROM hosts
            "#
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(hosts)
    }

    pub async fn host_add_profile(&self, hostname: &str, profile: Value) -> Result<(), DBError> {
        let mut host = match self.get_host(hostname).await? {
            Some(h) => h,
            None => return Err(DBError::Database(sqlx::Error::RowNotFound)),
        };

        host.profiles.0.push(profile);

        self.update_host(&CreateHost::from(host)).await?;

        Ok(())
    }

    pub async fn host_remove_profile(&self, hostname: &str, profile: Value) -> Result<(), DBError> {
        let mut host = match self.get_host(hostname).await? {
            Some(h) => h,
            None => return Err(DBError::Database(sqlx::Error::RowNotFound)),
        };

        if let Some(index) = host.profiles.0.iter().position(|e| *e == profile) {
            host.profiles.0.swap_remove(index);
        }

        self.update_host(&CreateHost::from(host)).await?;

        Ok(())
    }

    pub async fn host_add_option(&self, hostname: &str, option: Value) -> Result<(), DBError> {
        let mut host = match self.get_host(hostname).await? {
            Some(h) => h,
            None => return Err(DBError::Database(sqlx::Error::RowNotFound)),
        };

        host.options.0.push(option);

        self.update_host(&CreateHost::from(host)).await?;

        Ok(())
    }

    pub async fn host_remove_option(&self, hostname: &str, option: Value) -> Result<(), DBError> {
        let mut host = match self.get_host(hostname).await? {
            Some(h) => h,
            None => return Err(DBError::Database(sqlx::Error::RowNotFound)),
        };

        if let Some(index) = host.options.0.iter().position(|e| *e == option) {
            host.options.0.swap_remove(index);
        }

        self.update_host(&CreateHost::from(host)).await?;

        Ok(())
    }
}

#[cfg(test)]

mod tests {

    use serde_json::json;

    use super::DBError;
    use crate::{database::tests_utils::setup_test_db, prolyxena::CreateHost};

    #[tokio::test]

    async fn db_add_host_and_list_hosts() {
        let db = setup_test_db().await;

        let profiles = vec![json!({"Path": "./hardware.nix"})];

        let hardware = vec![json!({"Path": "./hardware.nix"})];

        let options = vec![json!({"sys.enable": {"Bool": true}})];

        let config = vec![json!({"sys.enable": {"Bool": true}})];

        let imports = vec![json!({"sys.enable": {"Bool": true}})];

        db.add_host(&CreateHost {
            hostname: "hostname".into(),
            ip: "ip".into(),
            system: "system".to_string(),
            remote_deploy: true,
            profiles,
            hardware,
            options,
            config,
            imports,
        })
        .await
        .expect("Fehler beim Hinzufügen des Hosts");

        let hosts = db.list_hosts().await.expect("Fehler beim Auslesen");

        assert_eq!(hosts.len(), 1);

        assert_eq!(hosts[0].hostname, "hostname");

        assert_eq!(hosts[0].ip, "ip");

        assert_eq!(hosts[0].system, "system".to_string());

        assert_eq!(hosts[0].profiles.0[0], json!({"Path": "./hardware.nix"}));

        assert_eq!(hosts[0].hardware.0[0], json!({"Path": "./hardware.nix"}));

        assert_eq!(hosts[0].options.0[0], json!({"sys.enable": {"Bool": true}}));

        assert_eq!(hosts[0].config.0[0], json!({"sys.enable": {"Bool": true}}));

        assert_eq!(hosts[0].imports.0[0], json!({"sys.enable": {"Bool": true}}));
    }

    #[tokio::test]

    async fn db_add_duplicate_host_fails() {
        let db = setup_test_db().await;

        let profiles = vec![json!({"Path": "./hardware.nix"})];

        let hardware = vec![json!({"Path": "./hardware.nix"})];

        let options = vec![json!({"sys.enable": {"Bool": true}})];

        let config = vec![json!({"sys.enable": {"Bool": true}})];

        let imports = vec![json!({"sys.enable": {"Bool": true}})];

        db.add_host(&CreateHost {
            hostname: "dup-node".into(),
            ip: "1.1.1.1".into(),
            system: "x86-64_linux".to_string(),
            remote_deploy: true,
            profiles: profiles.clone(),
            hardware: hardware.clone(),
            options: options.clone(),
            config: config.clone(),
            imports: imports.clone(),
        })
        .await
        .unwrap();

        let result = db
            .add_host(&CreateHost {
                hostname: "dup-node".into(),
                ip: "2.2.2.2".into(),
                system: "x86-64_linux".to_string(),
                remote_deploy: true,
                profiles,
                hardware,
                options,
                config,
                imports,
            })
            .await;

        assert!(result.is_err(), "Das Hinzufügen eines Duplikats sollte einen Fehler werfen");
    }

    #[tokio::test]

    async fn db_get_host_edge_cases() {
        let db = setup_test_db().await;

        let profiles = vec![json!({"Path": "./hardware.nix"})];

        let hardware = vec![json!({"Path": "./hardware.nix"})];

        let options = vec![json!({"sys.enable": {"Bool": true}})];

        let config = vec![json!({"sys.enable": {"Bool": true}})];

        let imports = vec![json!({"sys.enable": {"Bool": true}})];

        db.add_host(&CreateHost {
            hostname: "test".into(),
            ip: "1.1.1.1".into(),
            system: "x86-64_linux".to_string(),
            remote_deploy: true,
            profiles,
            hardware,
            options,
            config,
            imports,
        })
        .await
        .unwrap();

        let exist = db.get_host("test").await.unwrap();

        assert!(exist.is_some());

        let ghost = db.get_host("ghost-node").await.unwrap();

        assert!(ghost.is_none());
    }

    #[tokio::test]

    async fn db_delete_host_edge_cases() {
        let db = setup_test_db().await;

        let profiles = vec![json!({"Path": "./hardware.nix"})];

        let hardware = vec![json!({"Path": "./hardware.nix"})];

        let options = vec![json!({"sys.enable": {"Bool": true}})];

        let config = vec![json!({"sys.enable": {"Bool": true}})];

        let imports = vec![json!({"sys.enable": {"Bool": true}})];

        db.add_host(&CreateHost {
            hostname: "delete-me".into(),
            ip: "1.1.1.1".into(),
            system: "x86-64_linux".to_string(),
            remote_deploy: true,
            profiles,
            hardware,
            options,
            config,
            imports,
        })
        .await
        .unwrap();

        let affected = db.delete_host("delete-me").await.unwrap();

        assert_eq!(affected, 1);

        let affected_none = db.delete_host("ghost-node").await.unwrap();

        assert_eq!(affected_none, 0);
    }

    #[tokio::test]

    async fn db_profiles_crud() {
        let db = setup_test_db().await;

        let profiles = vec![];

        let hardware = vec![json!({"Path": "./hardware.nix"})];

        let options = vec![json!({"sys.enable": {"Bool": true}})];

        let config = vec![json!({"sys.enable": {"Bool": true}})];

        let imports = vec![json!({"sys.enable": {"Bool": true}})];

        db.add_host(&CreateHost {
            hostname: "profile-node".into(),
            ip: "1.1.1.1".into(),
            system: "x86-64_linux".to_string(),
            remote_deploy: true,
            profiles,
            hardware,
            options,
            config,
            imports,
        })
        .await
        .unwrap();

        db.host_add_profile("profile-node", json!({"Str": "web-server"})).await.unwrap();

        let host = db.get_host("profile-node").await.unwrap().unwrap();

        assert_eq!(host.profiles.0.len(), 1);

        assert_eq!(host.profiles.0[0], json!({"Str": "web-server"}));

        db.host_remove_profile("profile-node", json!({"Str": "web-server"})).await.unwrap();

        let host_after = db.get_host("profile-node").await.unwrap().unwrap();

        assert_eq!(host_after.profiles.0.len(), 0);

        let err = db.host_add_profile("ghost-node", json!({"Str": "web-server"})).await;

        assert!(matches!(err, Err(DBError::Database(sqlx::Error::RowNotFound))));

        let err_remove = db.host_remove_profile("ghost-node", json!({"Str": "web-server"})).await;

        assert!(matches!(err_remove, Err(DBError::Database(sqlx::Error::RowNotFound))));
    }

    #[tokio::test]

    async fn db_options_crud() {
        let db = setup_test_db().await;

        db.add_host(&CreateHost {
            hostname: "options-node".into(),
            ip: "10.10.10.10".into(),
            system: "x86-64_linux".to_string(),
            remote_deploy: true,
            profiles: vec![],
            hardware: vec![],
            options: vec![],
            config: vec![],
            imports: vec![],
        })
        .await
        .unwrap();

        db.host_add_option("options-node", json!({"port": {"Int": 80}})).await.unwrap();

        let host = db.get_host("options-node").await.unwrap().unwrap();

        assert_eq!(host.options.0.len(), 1);

        assert_eq!(host.options.0[0], json!({"port": {"Int": 80}}));

        db.host_remove_option("options-node", json!({"port": {"Int": 80}})).await.unwrap();

        let host_after = db.get_host("options-node").await.unwrap().unwrap();

        assert_eq!(host_after.options.0.len(), 0);

        let err = db.host_add_option("ghost-node", json!({"port": {"Int": 80}})).await;

        assert!(matches!(err, Err(DBError::Database(sqlx::Error::RowNotFound))));

        let err_remove = db.host_remove_option("ghost-node", json!({"port": {"Int": 80}})).await;

        assert!(matches!(err_remove, Err(DBError::Database(sqlx::Error::RowNotFound))));
    }
}
