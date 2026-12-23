use super::db::{DBGeneration, Database, GenerationStatus};

impl Database {
    pub async fn add_generation(&self) -> Result<i64, sqlx::Error> {
        sqlx::query_scalar("INSERT INTO generation DEFAULT VALUES RETURNING id").fetch_one(&self.pool).await
    }

    pub async fn get_generation(&self, id: i64) -> Result<Option<DBGeneration>, sqlx::Error> {
        sqlx::query_as(
            r#"
            SELECT
                id,
                created_at AS date,
                status
            FROM generation
            WHERE id = ?
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
    }

    /// Returns every generation started during this UTC Unix second, newest ID first.

    pub async fn get_generations(&self, date: i64) -> Result<Vec<DBGeneration>, sqlx::Error> {
        sqlx::query_as(
            r#"
            SELECT
                id,
                created_at AS date,
                status
            FROM generation
            WHERE created_at = ?
            ORDER BY id DESC
            "#,
        )
        .bind(date)
        .fetch_all(&self.pool)
        .await
    }

    pub async fn get_last_generation(&self) -> Result<Option<i64>, sqlx::Error> {
        sqlx::query_scalar("SELECT id FROM generation ORDER BY id DESC LIMIT 1").fetch_optional(&self.pool).await
    }

    pub async fn list_generations(&self) -> Result<Vec<DBGeneration>, sqlx::Error> {
        sqlx::query_as(
            r#"
            SELECT
                id,
                created_at AS date,
                status
            FROM generation
            ORDER BY id DESC
            "#,
        )
        .fetch_all(&self.pool)
        .await
    }

    pub async fn update_generation_status(&self, id: i64, status: &GenerationStatus) -> Result<u64, sqlx::Error> {
        let result = sqlx::query(
            r#"
            UPDATE generation
            SET status = ?
            WHERE id = ? AND status = 'started'
            "#,
        )
        .bind(status)
        .bind(id)
        .execute(&self.pool)
        .await?;

        Ok(result.rows_affected())
    }

    pub async fn delete_generation(&self, id: i64) -> Result<u64, sqlx::Error> {
        let result = sqlx::query("DELETE FROM generation WHERE id = ?").bind(id).execute(&self.pool).await?;

        Ok(result.rows_affected())
    }

    pub async fn clear_generations(&self) -> Result<u64, sqlx::Error> {
        Ok(sqlx::query("DELETE FROM generation").execute(&self.pool).await?.rows_affected())
    }
}

#[cfg(test)]

mod tests {

    use super::*;
    use crate::database::tests_utils::setup_test_db;

    #[tokio::test]

    async fn generation_lifecycle() {
        let db = setup_test_db().await;

        let id = db.add_generation().await.unwrap();

        let generation = db.get_generation(id).await.unwrap().unwrap();

        assert!(generation.date > 0);

        assert!(matches!(generation.status, GenerationStatus::Started));

        for status in [
            GenerationStatus::Failed,
            GenerationStatus::Unchanged,
            GenerationStatus::Finished,
        ] {
            // Each outcome belongs to a separate run.
            let run = db.add_generation().await.unwrap();

            assert_eq!(db.update_generation_status(run, &status.clone()).await.unwrap(), 1);

            let saved = db.get_generation(run).await.unwrap().unwrap();

            assert_eq!(saved.status, status);
        }

        assert_eq!(db.delete_generation(id).await.unwrap(), 1);

        assert!(db.get_generation(id).await.unwrap().is_none());

        assert_eq!(db.delete_generation(id).await.unwrap(), 0);

        assert_eq!(db.update_generation_status(id, &GenerationStatus::Failed).await.unwrap(), 0);

        assert_eq!(db.clear_generations().await.unwrap(), 3);

        assert!(db.list_generations().await.unwrap().is_empty());
    }

    #[tokio::test]

    async fn timestamp_lookup_keeps_runs_started_in_the_same_second() {
        let db = setup_test_db().await;

        sqlx::query(
            r#"
            INSERT INTO generation (created_at)
            VALUES (100), (101), (100)
            "#,
        )
        .execute(&db.pool)
        .await
        .unwrap();

        let all = db.list_generations().await.unwrap();

        assert_eq!(all.iter().map(|run| run.id).collect::<Vec<_>>(), [3, 2, 1]);

        let matching = db.get_generations(100).await.unwrap();

        assert_eq!(matching.iter().map(|run| run.id).collect::<Vec<_>>(), [3, 1]);

        assert!(db.get_generations(99).await.unwrap().is_empty());
    }
}
