use serde_json::Value;
use sqlx::types::Json;

use crate::{
    database::{
        Database,
        db::{DBError, DBPackage, compare_hash},
    },
    hashing::{ImportOutcome, content_hash},
    prolyxena::{CheckValidity, CreatePackage},
};

impl Database {
    pub async fn add_package(&self, package: &CreatePackage) -> Result<(), DBError> {
        let hash = content_hash(&serde_json::to_vec(&package).unwrap());

        package.check_nix().map_err(DBError::Invalid)?;

        let json_follows = Json(&package.follows);

        sqlx::query!(
            "INSERT INTO packages (name, url, flake, hash, follows) VALUES (?, ?, ?, ?, ?)",
            package.name,
            package.url,
            package.flake,
            hash,
            json_follows
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn update_package(&self, package: &CreatePackage) -> Result<(), DBError> {
        let hash = content_hash(&serde_json::to_vec(&package).unwrap());

        let json_follows = Json(&package.follows);

        sqlx::query!(
            r#"
        UPDATE packages 
        SET 
            name = ?, 
            url = ?, 
            flake = ?,
            hash = ?,
            follows = ?
        WHERE name = ?;
        "#,
            package.name,
            package.url,
            package.flake,
            hash,
            json_follows,
            package.name
        )
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn save_package_hash(
        &self,
        id: i64,
        base_hash: Option<&str>,
        package: &CreatePackage,
    ) -> Result<Option<String>, DBError> {
        let hash = super::validated_hash(package)?;

        let result = sqlx::query(
            "UPDATE packages
             SET name = ?, url = ?, flake = ?, follows = ?, hash = ?
             WHERE id = ? AND hash IS ?",
        )
        .bind(&package.name)
        .bind(&package.url)
        .bind(package.flake)
        .bind(Json(&package.follows))
        .bind(&hash)
        .bind(id)
        .bind(base_hash)
        .execute(&self.pool)
        .await?;

        Ok((result.rows_affected() == 1).then_some(hash))
    }

    pub async fn import_package(&self, package: &CreatePackage) -> Result<(), DBError> {
        let hash = content_hash(&serde_json::to_vec(&package).unwrap());

        package.check_nix().map_err(DBError::Invalid)?;

        let db_package = self.get_package(&package.name).await?;

        match compare_hash(db_package.as_ref(), &hash) {
            ImportOutcome::Created => {
                self.add_package(package).await?;

                Ok(())
            }
            ImportOutcome::Updated => self.update_package(package).await,
            ImportOutcome::Unchanged => Ok(()),
        }
    }

    pub async fn package_compare_hash(&self, name: &str, hash: &str) -> Result<ImportOutcome, DBError> {
        let package = self.get_package(name).await?;

        Ok(compare_hash(package.as_ref(), hash))
    }

    pub async fn delete_package(&self, name: &str) -> Result<u64, DBError> {
        let result = sqlx::query!("DELETE FROM packages WHERE name = ?", name).execute(&self.pool).await?;

        Ok(result.rows_affected())
    }

    pub async fn get_package(&self, name: &str) -> Result<Option<DBPackage>, DBError> {
        let package = sqlx::query_as!(DBPackage, "SELECT id as 'id!', name, url, flake, hash, follows as 'follows: Json<Vec<Value>>' FROM packages WHERE name = ?", name).fetch_optional(&self.pool).await?;

        Ok(package)
    }

    pub async fn list_packages(&self) -> Result<Vec<DBPackage>, DBError> {
        let packages = sqlx::query_as!(
            DBPackage,
            "SELECT id as 'id!', name, url, flake, hash, follows as 'follows: Json<Vec<Value>>' FROM packages"
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(packages)
    }
}
