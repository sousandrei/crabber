use sqlx::SqliteConnection;

use super::{CatalogError, Database, Result, metadata, resolution};
use crate::media::{Resolution, Title};

pub(super) async fn primary(db: &mut SqliteConnection, key: &str) -> Result<Option<String>> {
    Ok(sqlx::query_scalar!(
        "SELECT value FROM external_ids WHERE title_id = ? AND system = 'anilist' AND is_primary",
        key
    )
    .fetch_optional(db)
    .await?)
}

impl Database {
    /// Confirm the actual anime ID separately from a series provider's cross-links.
    ///
    /// # Errors
    /// Fails for missing or multiple primary IDs, invalid catalog data or database errors.
    pub async fn import_anime(&self, title: &Title) -> Result<Resolution> {
        let mut ids = title
            .external_ids
            .iter()
            .filter(|id| id.system() == "anilist");
        let value = ids.next().ok_or(CatalogError::InvalidTitle)?.value();
        if !title.anime || ids.next().is_some() {
            return Err(CatalogError::InvalidTitle);
        }

        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let result = resolution::resolve_title(&mut tx, title).await?;
        let key = match result {
            Resolution::Created(id) => id.to_string(),
            Resolution::Ambiguous => return Ok(result),
            Resolution::Matched(id) => {
                let key = id.to_string();
                if primary(&mut tx, &key)
                    .await?
                    .is_some_and(|known| known != value)
                {
                    tracing::warn!("anime link conflicts with the confirmed identity");
                    return Ok(Resolution::Ambiguous);
                }

                let mut preferred = title.metadata.clone();
                if let Some(existing) = metadata::read(&mut tx, &key).await? {
                    preferred.fill_missing(existing);
                }
                metadata::write(&mut tx, &key, &preferred).await?;
                sqlx::query!("UPDATE titles SET anime = TRUE WHERE id = ?", key)
                    .execute(&mut *tx)
                    .await?;
                key
            }
        };

        sqlx::query!(
            "UPDATE external_ids SET is_primary = TRUE
             WHERE title_id = ? AND system = 'anilist' AND value = ?",
            key,
            value
        )
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(result)
    }
}
