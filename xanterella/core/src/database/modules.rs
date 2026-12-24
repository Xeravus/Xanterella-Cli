use serde_json::Value;
use sqlx::types::Json;

use crate::{
    database::db::{DBError, DBModul, Database, compare_hash},
    hashing::{ImportOutcome, content_hash},
    prolyxena::{CheckValidity, CreateModul},
};

impl Database {
    pub async fn add_modul(&self, modul: &CreateModul) -> Result<(), DBError> {
        let hash = content_hash(&serde_json::to_vec(&modul).unwrap());

        modul.check_nix().map_err(DBError::Invalid)?;

        let json_options = Json(&modul.options);

        let json_config = Json(&modul.config);

        sqlx::query!(
            r#"
            INSERT INTO modules (name, desc, category, options, config, hash)
            VALUES (?, ?, ?, ?, ?, ?)
            "#,
            modul.name,
            modul.desc,
            modul.category,
            json_options,
            json_config,
            hash
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn update_modul(&self, modul: &CreateModul) -> Result<(), DBError> {
        let hash = content_hash(&serde_json::to_vec(&modul).unwrap());

        modul.check_nix().map_err(DBError::Invalid)?;

        let json_options = Json(&modul.options);

        let json_config = Json(&modul.config);

        sqlx::query!(
            r#"
                    UPDATE modules 
                    SET
                        name = ?,
                        desc = ?,
                        category = ?,
                        options = ?,
                        config = ?,
                        hash = ?
                    WHERE name = ?;
                    "#,
            modul.name,
            modul.desc,
            modul.category,
            json_options,
            json_config,
            hash,
            modul.name
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn save_modul_hash(
        &self,
        id: i64,
        base_hash: Option<&str>,
        modul: &CreateModul,
    ) -> Result<Option<String>, DBError> {
        let hash = super::validated_hash(modul)?;

        let result = sqlx::query(
            "UPDATE modules
             SET name = ?, desc = ?, category = ?, options = ?, config = ?, hash = ?
             WHERE id = ? AND hash IS ?",
        )
        .bind(&modul.name)
        .bind(&modul.desc)
        .bind(&modul.category)
        .bind(Json(&modul.options))
        .bind(Json(&modul.config))
        .bind(&hash)
        .bind(id)
        .bind(base_hash)
        .execute(&self.pool)
        .await?;

        Ok((result.rows_affected() == 1).then_some(hash))
    }

    pub async fn import_modul(&self, modul: &CreateModul) -> Result<(), DBError> {
        let hash = content_hash(&serde_json::to_vec(&modul).unwrap());

        let db_modul = self.get_modul(&modul.name).await?;

        match compare_hash(db_modul.as_ref(), &hash) {
            ImportOutcome::Created => {
                self.add_modul(modul).await?;

                Ok(())
            }
            ImportOutcome::Updated => self.update_modul(modul).await,
            ImportOutcome::Unchanged => Ok(()),
        }
    }

    pub async fn modul_compare_hash(&self, name: &str, hash: &str) -> Result<ImportOutcome, DBError> {
        let module = self.get_modul(name).await?;

        Ok(compare_hash(module.as_ref(), hash))
    }

    pub async fn list_modules(&self) -> Result<Vec<DBModul>, DBError> {
        let modules = sqlx::query_as!(
            DBModul,
            r#"
            SELECT
                id as 'id!',
                name,
                desc,
                category,
                options as 'options: Json<Vec<Value>>',
                config as 'config: Json<Vec<Value>>',
                hash
            FROM modules
            "#
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(modules)
    }

    pub async fn list_modules_category(&self, category: &str) -> Result<Vec<DBModul>, DBError> {
        let modules = sqlx::query_as!(
            DBModul,
            r#"
            SELECT
                id as 'id!',
                name,
                desc,
                category,
                options as 'options: Json<Vec<Value>>',
                config as 'config: Json<Vec<Value>>',
                hash
            FROM modules
            WHERE category = ?
            "#,
            category
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(modules)
    }

    pub async fn get_modul(&self, name: &str) -> Result<Option<DBModul>, DBError> {
        let modul = sqlx::query_as!(
            DBModul,
            r#"
            SELECT
                id as 'id!',
                name,
                desc,
                category,
                options as 'options: Json<Vec<Value>>',
                config as 'config: Json<Vec<Value>>',
                hash
            FROM modules
            WHERE name = ?
            "#,
            name
        )
        .fetch_optional(&self.pool)
        .await?;

        Ok(modul)
    }

    pub async fn delete_modul(&self, name: &str) -> Result<u64, DBError> {
        let result = sqlx::query!("DELETE FROM modules WHERE name = ?", name).execute(&self.pool).await?;

        Ok(result.rows_affected())
    }
}

#[cfg(test)]

mod tests {

    use serde_json::json;

    use crate::{database::tests_utils::setup_test_db, prolyxena::CreateModul};

    #[tokio::test]

    async fn db_add_modul_and_list_modul() {
        let db = setup_test_db().await;

        let options = vec![json!({"sys.enable": {"Bool": true}})];

        let config = vec![json!({"sys.enable": {"Bool": true}})];

        db.add_modul(&CreateModul {
            name: "test-modul1".into(),
            desc: "test modul nr1".into(),
            category: "test-cat".into(),
            options,
            config,
        })
        .await
        .expect("Fehler beim Hinzufügen des Modules");

        let modules = db.list_modules().await.expect("Fehler beim Auslesen");

        assert_eq!(modules.len(), 1);

        assert_eq!(modules[0].name, "test-modul1");

        assert_eq!(modules[0].desc, "test modul nr1");

        assert_eq!(modules[0].category, "test-cat");

        assert_eq!(modules[0].options.0[0], json!({"sys.enable": {"Bool": true}}));

        assert_eq!(modules[0].config.0[0], json!({"sys.enable": {"Bool": true}}));
    }

    #[tokio::test]

    async fn db_get_modul() {
        let db = setup_test_db().await;

        db.add_modul(&CreateModul {
            name: "test-mod".into(),
            desc: "desc".into(),
            category: "cat".into(),
            options: vec![],
            config: vec![],
        })
        .await
        .unwrap();

        let get1 = db.get_modul("test-mod").await.unwrap();

        assert!(get1.is_some());

        let get2 = db.get_modul("ghost-mod").await.unwrap();

        assert!(get2.is_none());
    }

    #[tokio::test]

    async fn db_list_modules_category() {
        let db = setup_test_db().await;

        db.add_modul(&CreateModul {
            name: "mod1".into(),
            desc: "desc".into(),
            category: "cat-a".into(),
            options: vec![],
            config: vec![],
        })
        .await
        .unwrap();

        db.add_modul(&CreateModul {
            name: "mod2".into(),
            desc: "desc".into(),
            category: "cat-a".into(),
            options: vec![],
            config: vec![],
        })
        .await
        .unwrap();

        db.add_modul(&CreateModul {
            name: "mod3".into(),
            desc: "desc".into(),
            category: "cat-b".into(),
            options: vec![],
            config: vec![],
        })
        .await
        .unwrap();

        let cat_a = db.list_modules_category("cat-a").await.unwrap();

        assert_eq!(cat_a.len(), 2);

        let cat_c = db.list_modules_category("cat-c").await.unwrap();

        assert_eq!(cat_c.len(), 0);
    }

    #[tokio::test]

    async fn db_delete_modul() {
        let db = setup_test_db().await;

        db.add_modul(&CreateModul {
            name: "test-mod".into(),
            desc: "desc".into(),
            category: "cat".into(),
            options: vec![],
            config: vec![],
        })
        .await
        .unwrap();

        let affected_rows = db.delete_modul("test-mod").await.unwrap();

        let modules = db.list_modules().await.unwrap();

        assert_eq!(affected_rows, 1);

        assert_eq!(modules.len(), 0);

        let affected_none = db.delete_modul("ghost-mod").await.unwrap();

        assert_eq!(affected_none, 0);
    }
}
