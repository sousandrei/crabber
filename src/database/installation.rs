use super::Database;
use crate::secret;
use serde_json::Value;
use std::path::Path;

impl Database {
    pub(crate) async fn installation(&self, key: &Path) -> anyhow::Result<Option<Value>> {
        let blob = sqlx::query_scalar!("SELECT settings FROM installation WHERE id=1")
            .fetch_optional(&self.pool)
            .await?;
        blob.map(|data| secret::open(key, "installation", data))
            .transpose()
            .map_err(Into::into)
    }

    pub(crate) async fn save_installation(
        &self,
        key: &Path,
        settings: &Value,
    ) -> anyhow::Result<()> {
        let blob = secret::seal(key, "installation", settings)?;
        sqlx::query!(
            "INSERT OR REPLACE INTO installation(id,settings) VALUES(1,?)",
            blob
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
