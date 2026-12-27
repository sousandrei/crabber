use super::Database;
use crate::media::TitleId;
use sqlx::SqliteConnection;

pub(crate) struct Connection {
    pub server_id: String,
    pub encrypted_account: Option<Vec<u8>>,
}

impl Database {
    pub(crate) async fn jellyfin_connection(&self) -> sqlx::Result<Option<Connection>> {
        sqlx::query_as!(
            Connection,
            "SELECT server_id, encrypted_account FROM jellyfin_server WHERE id=1"
        )
        .fetch_optional(&self.pool)
        .await
    }

    pub(crate) async fn upgrade_jellyfin(&self, server: &str, blob: &[u8]) -> sqlx::Result<()> {
        let saved = sqlx::query!("UPDATE jellyfin_server SET encrypted_account=? WHERE server_id=? AND encrypted_account IS NOT NULL",blob,server)
            .execute(&self.pool).await?;
        if saved.rows_affected() != 1 {
            return Err(sqlx::Error::RowNotFound);
        }
        Ok(())
    }

    pub(crate) async fn pin_jellyfin(
        &self,
        id: &str,
        account: &[u8],
        urls: Option<(&str, Option<&str>)>,
    ) -> sqlx::Result<()> {
        let mut tx = self.pool.begin().await?;
        let result = sqlx::query!(
            "INSERT INTO jellyfin_server(id,server_id,encrypted_account) VALUES (1,?,?)
            ON CONFLICT(id) DO UPDATE SET encrypted_account=excluded.encrypted_account
            WHERE jellyfin_server.server_id=excluded.server_id AND jellyfin_server.encrypted_account IS NULL",
            id,
            account
        )
        .execute(&mut *tx)
        .await?;
        if result.rows_affected() != 1 {
            return Err(sqlx::Error::RowNotFound);
        }
        if let Some((url, public)) = urls {
            for (name, value) in [("jellyfin.url", Some(url)), ("jellyfin.public_url", public)] {
                if let Some(value) = value {
                    sqlx::query!(
                        "INSERT OR REPLACE INTO shared_settings(name,value) VALUES(?,?)",
                        name,
                        value
                    )
                    .execute(&mut *tx)
                    .await?;
                }
            }
        }
        tx.commit().await
    }

    pub(crate) async fn jellyfin_item(&self, title: TitleId) -> sqlx::Result<Option<String>> {
        let key = title.to_string();
        sqlx::query_scalar!("SELECT item_id FROM jellyfin_items WHERE title_id=?", key)
            .fetch_optional(&self.pool)
            .await
    }

    pub(crate) async fn match_jellyfin(&self, title: TitleId, item: &str) -> sqlx::Result<()> {
        let key = title.to_string();
        sqlx::query!(
            "INSERT OR REPLACE INTO jellyfin_items(title_id,item_id) VALUES(?,?)",
            key,
            item
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub(crate) async fn affected_titles(&self, item: &str) -> sqlx::Result<Vec<String>> {
        sqlx::query_scalar!("SELECT title_id FROM jellyfin_items WHERE item_id=?", item)
            .fetch_all(&self.pool)
            .await
    }

    pub(crate) async fn provider_titles(
        &self,
        system: &str,
        value: &str,
    ) -> sqlx::Result<Vec<String>> {
        sqlx::query_scalar!(
            "SELECT e.title_id FROM external_ids e JOIN titles t ON t.id=e.title_id
             WHERE e.system=? AND e.value=? AND t.kind IN ('movie','episode','special','scene')",
            system,
            value
        )
        .fetch_all(&self.pool)
        .await
    }

    pub(crate) async fn tracked_items(&self) -> sqlx::Result<Vec<String>> {
        sqlx::query_scalar!("SELECT DISTINCT item_id FROM jellyfin_items")
            .fetch_all(&self.pool)
            .await
    }

    pub(crate) async fn unmatch_jellyfin(&self, item: &str) -> sqlx::Result<()> {
        sqlx::query!("DELETE FROM jellyfin_items WHERE item_id=?", item)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub(crate) fn credential_file(&self) -> std::path::PathBuf {
        self.path.with_file_name("jellyfin.key")
    }

    // Queue refreshes in the transaction that changes the verified file manifest.
    pub(super) async fn queue_library(
        &self,
        tx: &mut SqliteConnection,
        root: &std::path::Path,
        file: &str,
        title: crate::media::MediaId,
        update: jellyfin::Update,
    ) -> sqlx::Result<()> {
        let Some(library) = self.library.get() else {
            return Ok(());
        };
        if self.media_root.is_some() {
            let key = title.to_string();
            sqlx::query!(
                "INSERT OR REPLACE INTO scheduled_jobs(kind,scope,scheduled_at,next_run)
                VALUES ('publish',?,unixepoch(),unixepoch())",
                key
            )
            .execute(tx)
            .await?;
            return Ok(());
        }
        let Some(path) = library.map(&root.join(file)) else {
            return Ok(());
        };
        let scope = serde_json::to_string(&(title, path, update))
            .map_err(|e| sqlx::Error::Protocol(e.to_string()))?;
        sqlx::query!(
            "INSERT OR REPLACE INTO scheduled_jobs(kind,scope,scheduled_at,next_run) VALUES ('jellyfin',?,unixepoch(),unixepoch())",
            scope
        )
        .execute(tx)
        .await?;
        Ok(())
    }
}
