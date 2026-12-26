use super::Database;
impl Database {
    pub(crate) async fn definitions(&self) -> sqlx::Result<Option<Vec<u8>>> {
        sqlx::query_scalar!("SELECT archive FROM indexer_catalog WHERE id=1")
            .fetch_optional(&self.pool)
            .await
    }
    pub(crate) async fn save_definitions(&self, data: &[u8]) -> sqlx::Result<()> {
        sqlx::query!("INSERT OR REPLACE INTO indexer_catalog VALUES(1,?)", data)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
    pub(crate) async fn indexers(&self) -> sqlx::Result<Vec<(String, Vec<u8>)>> {
        Ok(sqlx::query!("SELECT id,encrypted FROM indexer_settings")
            .fetch_all(&self.pool)
            .await?
            .into_iter()
            .map(|r| (r.id, r.encrypted))
            .collect())
    }
    pub(crate) async fn save_indexer(&self, id: &str, data: &[u8]) -> sqlx::Result<()> {
        sqlx::query!(
            "INSERT OR REPLACE INTO indexer_settings VALUES(?,?)",
            id,
            data
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }
    pub(crate) fn key_path(&self) -> std::path::PathBuf {
        self.path.with_file_name("indexers.key")
    }
}
