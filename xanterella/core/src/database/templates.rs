use serde_json::Value;
use sqlx::types::Json;

use crate::{
    database::db::{DBError, DBTemplate, Database, compare_hash},
    hashing::{ImportOutcome, content_hash},
    prolyxena::CreateTemplate,
};

impl Database {
    pub async fn add_template(&self, template: &CreateTemplate) -> Result<(), sqlx::Error> {
        let hash = content_hash(&serde_json::to_vec(&template).unwrap());

        let json_config = Json(&template.config);

        sqlx::query!(
            "INSERT INTO templates (name, path, config, hash) VALUES (?, ?, ?, ?)",
            template.name,
            template.path,
            json_config,
            hash
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn update_template(&self, template: &CreateTemplate) -> Result<(), sqlx::Error> {
        let hash = content_hash(&serde_json::to_vec(&template).unwrap());

        let json_config = Json(&template.config);

        sqlx::query!(
            r#"
                    UPDATE templates 
                    SET
                        name = ?,
                        path = ?,
                        config = ?,
                        hash = ?
                    WHERE name = ?;
                    "#,
            template.name,
            template.path,
            json_config,
            hash,
            template.name
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn save_template_source(
        &self,
        id: i64,
        base_hash: Option<&str>,
        template: &CreateTemplate,
    ) -> Result<Option<String>, sqlx::Error> {
        let bytes = serde_json::to_vec(template).map_err(|e| sqlx::Error::Encode(Box::new(e)))?;

        let hash = content_hash(&bytes);

        let result = sqlx::query("UPDATE templates SET config = ?, hash = ? WHERE id = ? AND hash IS ?")
            .bind(Json(&template.config))
            .bind(&hash)
            .bind(id)
            .bind(base_hash)
            .execute(&self.pool)
            .await?;

        Ok((result.rows_affected() == 1).then_some(hash))
    }

    pub async fn delete_template(&self, name: &str) -> Result<u64, sqlx::Error> {
        let result = sqlx::query!("DELETE FROM templates WHERE name = ?", name).execute(&self.pool).await?;

        Ok(result.rows_affected())
    }

    pub async fn save_template_hash(
        &self,
        id: i64,
        base_hash: Option<&str>,
        template: &CreateTemplate,
    ) -> Result<Option<String>, DBError> {
        let hash = super::validated_hash(template)?;

        let result = sqlx::query(
            "UPDATE templates
             SET name = ?, path = ?, config = ?, hash = ?
             WHERE id = ? AND hash IS ?",
        )
        .bind(&template.name)
        .bind(&template.path)
        .bind(Json(&template.config))
        .bind(&hash)
        .bind(id)
        .bind(base_hash)
        .execute(&self.pool)
        .await?;

        Ok((result.rows_affected() == 1).then_some(hash))
    }

    pub async fn import_template(&self, template: &CreateTemplate) -> Result<(), sqlx::Error> {
        let hash = content_hash(&serde_json::to_vec(&template).unwrap());

        let db_template = self.get_template(&template.name).await?;

        match compare_hash(db_template.as_ref(), &hash) {
            ImportOutcome::Created => {
                self.add_template(template).await?;

                Ok(())
            }
            ImportOutcome::Updated => self.update_template(template).await,
            ImportOutcome::Unchanged => Ok(()),
        }
    }

    pub async fn template_compare_hash(&self, name: &str, hash: &str) -> Result<ImportOutcome, sqlx::Error> {
        let template = self.get_template(name).await?;

        Ok(compare_hash(template.as_ref(), hash))
    }

    pub async fn get_template(&self, name: &str) -> Result<Option<DBTemplate>, sqlx::Error> {
        let template = sqlx::query_as!(
            DBTemplate,
            r#"
            SELECT
                id as 'id!',
                name,
                path,
                config as 'config: Json<Vec<Value>>',
                hash
            FROM templates
            WHERE name = ?
            "#,
            name
        )
        .fetch_optional(&self.pool)
        .await?;

        Ok(template)
    }

    pub async fn list_templates(&self) -> Result<Vec<DBTemplate>, sqlx::Error> {
        let templates = sqlx::query_as!(
            DBTemplate,
            r#"
            SELECT
                id as 'id!',
                name,
                path,
                config as 'config: Json<Vec<Value>>',
                hash
            FROM templates
            "#
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(templates)
    }
}

#[cfg(test)]

mod tests {

    use crate::{database::tests_utils::setup_test_db, prolyxena::CreateTemplate};

    #[tokio::test]

    async fn db_add_template() {
        let db = setup_test_db().await;

        let value = Vec::new();

        let result = db
            .add_template(&CreateTemplate {
                name: "test".into(),
                path: "test.test".into(),
                config: value,
            })
            .await;

        assert!(result.is_ok());
    }

    #[tokio::test]

    async fn db_add_template_and_list_template() {
        let db = setup_test_db().await;

        let value = Vec::new();

        db.add_template(&CreateTemplate {
            name: "test".into(),
            path: "test.test".into(),
            config: value.clone(),
        })
        .await
        .expect("Fehler beim Hinzufügen der Raw-File");

        let templates = db.list_templates().await.expect("Fehler beim Auslesen");

        assert_eq!(templates[0].name, "test");

        assert_eq!(templates[0].path, "test.test");

        assert_eq!(templates[0].config, sqlx::types::Json(Vec::new()));
    }

    #[tokio::test]

    async fn db_add_duplicate_fails() {
        let db = setup_test_db().await;

        let value = Vec::new();

        db.add_template(&CreateTemplate {
            name: "test".into(),
            path: "test.test".into(),
            config: value.clone(),
        })
        .await
        .expect("Fehler beim Hinzufügen der Raw-File");

        let result = db
            .add_template(&CreateTemplate {
                name: "test".into(),
                path: "test.test.test".into(),
                config: value,
            })
            .await;

        assert!(result.is_err(), "Das Hinzufügen eines Duplikates sollte einen Fehler werfen");
    }

    #[tokio::test]

    async fn db_get_template_edge_cases() {
        let db = setup_test_db().await;

        let value = Vec::new();

        db.add_template(&CreateTemplate {
            name: "test".into(),
            path: "test.test".into(),
            config: value,
        })
        .await
        .unwrap();

        let exist = db.get_template("test").await;

        assert!(exist.is_ok());

        assert!(exist.unwrap().is_some());

        let ghost = db.get_template("ghost").await;

        assert!(ghost.is_ok());

        assert!(ghost.unwrap().is_none());
    }

    #[tokio::test]

    async fn db_delete_template_edge_cases() {
        let db = setup_test_db().await;

        let value = Vec::new();

        db.add_template(&CreateTemplate {
            name: "test".into(),
            path: "test.test".into(),
            config: value,
        })
        .await
        .unwrap();

        let affected = db.delete_template("test").await;

        assert!(affected.is_ok());

        assert_eq!(affected.unwrap(), 1);

        let affected_none = db.delete_template("ghost").await;

        assert!(affected_none.is_ok());

        assert_eq!(affected_none.unwrap(), 0);
    }
}
