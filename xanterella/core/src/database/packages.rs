use crate::database::db::DBPackage;
use crate::prolyxena::CreatePackage;
use crate::database::Database;
use crate::database::db::compare_hash;
use crate::hashing::ImportOutcome;
use crate::hashing::content_hash;
use serde_json::Value;
use sqlx::types::Json;

impl Database {
    pub async fn add_package(&self, package: &CreatePackage) -> Result<(), sqlx::Error> {
        let hash = content_hash(&serde_json::to_vec(&package).unwrap());
        let json_follows = Json(&package.follows);
        sqlx::query!("INSERT INTO packages (name, url, flake, hash, follows) VALUES (?, ?, ?, ?, ?)", package.name, package.url, package.flake, hash, json_follows).execute(&self.pool).await?;
        Ok(())
    }

    pub async fn update_package(&self, package: &CreatePackage) -> Result<(), sqlx::Error> {
        let hash = content_hash(&serde_json::to_vec(&package).unwrap());
        let json_follows = Json(&package.follows);
        sqlx::query!(r#"
        UPDATE packages 
        SET 
            name = ?, 
            url = ?, 
            flake = ?,
            hash = ?,
            follows = ?
        WHERE name = ?;
        "#, package.name, package.url, package.flake, hash, json_follows, package.name).execute(&self.pool).await?;
        Ok(())
    }

    pub async fn import_package(&self, package: &CreatePackage) -> Result<(), sqlx::Error> {
        let hash = content_hash(&serde_json::to_vec(&package).unwrap());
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

    pub async fn package_compare_hash(&self, name: &str, hash: &str) -> Result<ImportOutcome, sqlx::Error> {
        let package = self.get_package(name).await?;
        Ok(compare_hash(package.as_ref(), hash))
    }

    pub async fn delete_package(&self, name: &str) -> Result<u64, sqlx::Error> {
        let result = sqlx::query!("DELETE FROM packages WHERE name = ?", name).execute(&self.pool).await?;
        Ok(result.rows_affected())
    }

    pub async fn get_package(&self, name: &str) -> Result<Option<DBPackage>, sqlx::Error> {
        let package = sqlx::query_as!(DBPackage, "SELECT id as 'id!', name, url, flake, hash, follows as 'follows: Json<Vec<Value>>' FROM packages WHERE name = ?", name).fetch_optional(&self.pool).await?;
        Ok(package)
    }

    pub async fn list_packages(&self) -> Result<Vec<DBPackage>, sqlx::Error> {
        let packages = sqlx::query_as!(DBPackage, "SELECT id as 'id!', name, url, flake, hash, follows as 'follows: Json<Vec<Value>>' FROM packages").fetch_all(&self.pool).await?;
        Ok(packages)
    }
}
