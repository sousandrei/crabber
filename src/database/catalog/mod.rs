mod anime;
mod cache;
mod memberships;
mod metadata;
mod resolution;
mod series;
#[cfg(test)]
mod tests;
mod types;

use std::collections::BTreeSet;

use sqlx::SqliteConnection;

use super::Database;
use crate::media::{ExternalId, InvalidId, InvalidMembership, Item, Title, TitleId};

#[derive(Debug, thiserror::Error)]
pub enum CatalogError {
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error("invalid discovery cache encoding")]
    Encoding(#[from] serde_json::Error),
    #[error(transparent)]
    Identifier(#[from] InvalidId),
    #[error(transparent)]
    Membership(#[from] InvalidMembership),
    #[error("title does not exist")]
    MissingTitle,
    #[error("invalid stored title type or classification")]
    InvalidTitle,
    #[error("invalid stored numeric field")]
    InvalidNumber(#[from] std::num::TryFromIntError),
}

type Result<T> = std::result::Result<T, CatalogError>;

impl Database {
    pub(crate) async fn catalog_item(
        &self,
        id: uuid::Uuid,
        audience: crate::media::Audience,
    ) -> Result<Option<Item>> {
        let key = id.to_string();
        let row = sqlx::query!("SELECT kind, audience, anime FROM titles WHERE id = ?", key)
            .fetch_optional(&self.pool)
            .await?;
        let Some(row) = row.filter(|r| r.audience == types::audience(audience)) else {
            return Ok(None);
        };
        Ok(Some(types::item(&key, &row.kind)?))
    }

    /// Read a consistent snapshot of a title, including its external mappings.
    ///
    /// # Errors
    /// Fails on database errors or malformed stored values.
    pub async fn title(&self, id: TitleId) -> Result<Option<Title>> {
        let mut tx = self.pool.begin().await?;
        let key = id.to_string();
        let row = sqlx::query!("SELECT kind, audience, anime FROM titles WHERE id = ?", key)
            .fetch_optional(&mut *tx)
            .await?;

        let Some(row) = row else { return Ok(None) };
        let item = types::item(&key, &row.kind)?;
        if item.id() != id {
            return Err(CatalogError::InvalidTitle);
        }

        let title = Title {
            item,
            audience: types::parse_audience(&row.audience)?,
            anime: row.anime,
            external_ids: read_ids(&mut tx, &key).await?,
            metadata: metadata::read(&mut tx, &key).await?.unwrap_or_default(),
        };

        tx.commit().await?;
        Ok(Some(title))
    }
}

async fn read_ids(db: &mut SqliteConnection, id: &str) -> Result<BTreeSet<ExternalId>> {
    let rows = sqlx::query!(
        "SELECT system, value FROM external_ids WHERE title_id = ?",
        id
    )
    .fetch_all(db)
    .await?;
    rows.into_iter()
        .map(|r| Ok(ExternalId::new(&r.system, &r.value)?))
        .collect()
}

async fn write_ids(db: &mut SqliteConnection, id: &str, ids: &BTreeSet<ExternalId>) -> Result<()> {
    for external in ids {
        let system = external.system();
        let value = external.value();
        sqlx::query!(
            "INSERT INTO external_ids (title_id, system, value) VALUES (?, ?, ?)
                      ON CONFLICT DO NOTHING",
            id,
            system,
            value
        )
        .execute(&mut *db)
        .await?;
    }
    Ok(())
}

async fn lookup_item(db: &mut SqliteConnection, id: TitleId) -> Result<Item> {
    let key = id.to_string();
    let kind = sqlx::query_scalar!("SELECT kind FROM titles WHERE id = ?", key)
        .fetch_optional(db)
        .await?
        .ok_or(CatalogError::MissingTitle)?;
    let item = types::item(&key, &kind)?;
    if item.id() != id {
        return Err(CatalogError::InvalidTitle);
    }
    Ok(item)
}
