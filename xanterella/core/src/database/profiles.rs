use serde_json::Value;
use sqlx::types::Json;

use crate::{
    database::{
        Database,
        db::{DBError, DBHost, DBProfile, compare_hash},
    },
    hashing::{ImportOutcome, content_hash},
    prolyxena::{CheckValidity, CreateProfile},
};

impl Database {
    pub async fn add_profile(&self, profile: &CreateProfile) -> Result<(), DBError> {
        let hash = content_hash(&serde_json::to_vec(&profile).unwrap());

        profile.check_nix().map_err(DBError::Invalid)?;

        let json_options = Json(&profile.options);

        sqlx::query!(
            "INSERT INTO profiles (name, dir, options, hash) VALUES (?, ?, ?, ?)",
            profile.name,
            profile.dir,
            json_options,
            hash
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn update_profile(&self, profile: &CreateProfile) -> Result<(), DBError> {
        let hash = content_hash(&serde_json::to_vec(&profile).unwrap());

        profile.check_nix().map_err(DBError::Invalid)?;

        let json_options = Json(&profile.options);

        sqlx::query!(
            r#"
                    UPDATE profiles 
                    SET 
                        name = ?,
                        dir = ?,
                        options = ?,
                        hash = ?
                    WHERE name = ?;
                    "#,
            profile.name,
            profile.dir,
            json_options,
            hash,
            profile.name
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn save_profile_hash(
        &self,
        id: i64,
        base_hash: Option<&str>,
        profile: &CreateProfile,
    ) -> Result<Option<String>, DBError> {
        let hash = super::validated_hash(profile)?;

        let result = sqlx::query(
            "UPDATE profiles
             SET name = ?, dir = ?, options = ?, hash = ?
             WHERE id = ? AND hash IS ?",
        )
        .bind(&profile.name)
        .bind(&profile.dir)
        .bind(Json(&profile.options))
        .bind(&hash)
        .bind(id)
        .bind(base_hash)
        .execute(&self.pool)
        .await?;

        Ok((result.rows_affected() == 1).then_some(hash))
    }

    pub async fn import_profile(&self, profile: &CreateProfile) -> Result<(), DBError> {
        let hash = content_hash(&serde_json::to_vec(&profile).unwrap());

        let db_profile = self.get_profile(&profile.name).await?;

        match compare_hash(db_profile.as_ref(), &hash) {
            ImportOutcome::Created => {
                self.add_profile(profile).await?;

                Ok(())
            }
            ImportOutcome::Updated => self.update_profile(profile).await,
            ImportOutcome::Unchanged => Ok(()),
        }
    }

    pub async fn profile_compare_hash(&self, name: &str, hash: &str) -> Result<ImportOutcome, DBError> {
        let profile = self.get_profile(name).await?;

        Ok(compare_hash(profile.as_ref(), hash))
    }

    pub async fn list_profiles(&self) -> Result<Vec<DBProfile>, DBError> {
        let profiles = sqlx::query_as!(
            DBProfile,
            r#"
            SELECT
                id as 'id!',
                name,
                dir,
                options as 'options: Json<Vec<Value>>',
                hash
            FROM profiles
            "#
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(profiles)
    }

    pub async fn get_profile(&self, name: &str) -> Result<Option<DBProfile>, DBError> {
        let profile = sqlx::query_as!(
            DBProfile,
            r#"
            SELECT
                id as 'id!',
                name,
                dir,
                options as 'options: Json<Vec<Value>>',
                hash
            FROM profiles
            WHERE name = ?
            "#,
            name
        )
        .fetch_optional(&self.pool)
        .await?;

        Ok(profile)
    }

    pub async fn delete_profile(&self, name: &str) -> Result<u64, DBError> {
        let result = sqlx::query!("DELETE FROM profiles WHERE name = ?", name).execute(&self.pool).await?;

        Ok(result.rows_affected())
    }

    pub async fn profile_get_hosts(&self, profile_name: &str) -> Result<Vec<DBHost>, DBError> {
        let hosts = sqlx::query_as!(
            DBHost,
            r#"
            SELECT 
                id as "id!", 
                hostname, 
                ip, 
                system,
                remote_deploy,
                profiles as "profiles: Json<Vec<Value>>", 
                hardware as "hardware: Json<Vec<Value>>", 
                options as "options: Json<Vec<Value>>",
                config as "config: Json<Vec<Value>>",
                imports as "imports: Json<Vec<Value>>",
                hash
            FROM hosts 
            WHERE EXISTS (
                SELECT 1 FROM json_each(profiles)
                WHERE CASE type
                    WHEN 'text' THEN value
                    WHEN 'object' THEN coalesce(json_extract(value, '$.Path'), json_extract(value, '$.Str'))
                END = ?
            )
            "#,
            profile_name
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(hosts)
    }

    pub async fn profile_add_option(&self, profile_name: &str, option: Value) -> Result<(), DBError> {
        let mut profile = match self.get_profile(profile_name).await? {
            Some(p) => p,
            None => return Err(DBError::Database(sqlx::Error::RowNotFound)),
        };

        profile.options.0.push(option);

        self.update_profile(&CreateProfile::from(profile)).await?;

        Ok(())
    }

    pub async fn profile_remove_option(&self, profile_name: &str, option: Value) -> Result<(), DBError> {
        let mut profile = match self.get_profile(profile_name).await? {
            Some(p) => p,
            None => return Err(DBError::Database(sqlx::Error::RowNotFound)),
        };

        if let Some(index) = profile.options.0.iter().position(|e| *e == option) {
            profile.options.0.swap_remove(index);
        }

        self.update_profile(&CreateProfile::from(profile)).await?;

        Ok(())
    }
}

#[cfg(test)]

mod tests {

    use serde_json::json;

    use super::DBError;
    use crate::{
        database::tests_utils::setup_test_db,
        prolyxena::{CreateHost, CreateProfile},
    };

    #[tokio::test]

    async fn db_add_profile_and_list_profiles() {
        let db = setup_test_db().await;

        let options = vec![json!({"sys.enable": {"Bool": true}})];

        db.add_profile(&CreateProfile {
            name: "web-server".into(),
            dir: "profiles/server".into(),
            options,
        })
        .await
        .expect("Fehler beim Hinzufügen des Profils");

        let profiles = db.list_profiles().await.expect("Fehler beim Auslesen");

        assert_eq!(profiles.len(), 1);

        assert_eq!(profiles[0].name, "web-server");

        assert_eq!(profiles[0].dir, "profiles/server");

        assert_eq!(profiles[0].options.0[0], json!({"sys.enable": {"Bool": true}}));
    }

    #[tokio::test]

    async fn db_get_profile_edge_cases() {
        let db = setup_test_db().await;

        db.add_profile(&CreateProfile {
            name: "test-profile".into(),
            dir: "dir".into(),
            options: vec![],
        })
        .await
        .unwrap();

        let exist = db.get_profile("test-profile").await.unwrap();

        assert!(exist.is_some());

        let ghost = db.get_profile("ghost-profile").await.unwrap();

        assert!(ghost.is_none());
    }

    #[tokio::test]

    async fn db_delete_profile_edge_cases() {
        let db = setup_test_db().await;

        db.add_profile(&CreateProfile {
            name: "delete-me".into(),
            dir: "dir".into(),
            options: vec![],
        })
        .await
        .unwrap();

        let affected = db.delete_profile("delete-me").await.unwrap();

        assert_eq!(affected, 1);

        let affected_none = db.delete_profile("ghost-profile").await.unwrap();

        assert_eq!(affected_none, 0);
    }

    #[tokio::test]

    async fn db_profile_options_crud() {
        let db = setup_test_db().await;

        db.add_profile(&CreateProfile {
            name: "options-profile".into(),
            dir: "dir".into(),
            options: vec![],
        })
        .await
        .unwrap();

        db.profile_add_option("options-profile", json!({"port": {"Int": 8080}})).await.unwrap();

        let profile = db.get_profile("options-profile").await.unwrap().unwrap();

        assert_eq!(profile.options.0.len(), 1);

        assert_eq!(profile.options.0[0], json!({"port": {"Int": 8080}}));

        db.profile_remove_option("options-profile", json!({"port": {"Int": 8080}})).await.unwrap();

        let profile_after = db.get_profile("options-profile").await.unwrap().unwrap();

        assert_eq!(profile_after.options.0.len(), 0);

        let err_add = db.profile_add_option("ghost-profile", json!({"port": {"Int": 8080}})).await;

        assert!(matches!(err_add, Err(DBError::Database(sqlx::Error::RowNotFound))));

        let err_remove = db.profile_remove_option("ghost-profile", json!({"port": {"Int": 8080}})).await;

        assert!(matches!(err_remove, Err(DBError::Database(sqlx::Error::RowNotFound))));
    }

    #[tokio::test]

    async fn db_profile_get_hosts() {
        let db = setup_test_db().await;

        let profiles = vec![json!({"Path": "target-profile"}), json!({"Str": "other-profile"})];

        db.add_host(&CreateHost {
            hostname: "test-node".into(),
            ip: "1.1.1.1".into(),
            system: "x86-64_linux".to_string(),
            remote_deploy: true,
            profiles,
            hardware: vec![],
            options: vec![],
            config: vec![],
            imports: vec![],
        })
        .await
        .unwrap();

        db.add_host(&CreateHost {
            hostname: "other-node".into(),
            ip: "2.2.2.2".into(),
            system: "x86-64_linux".to_string(),
            remote_deploy: true,
            profiles: vec![json!({"Str": "other-profile"})],
            hardware: vec![],
            options: vec![],
            config: vec![],
            imports: vec![],
        })
        .await
        .unwrap();

        let hosts = db.profile_get_hosts("target-profile").await.unwrap();

        assert_eq!(hosts.len(), 1);

        assert_eq!(hosts[0].hostname, "test-node");

        let empty_hosts = db.profile_get_hosts("ghost-profile").await.unwrap();

        assert_eq!(empty_hosts.len(), 0);
    }
}
