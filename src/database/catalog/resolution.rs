use std::collections::BTreeMap;

use super::{Database, Result, SqliteConnection, Title, metadata, read_ids, types, write_ids};
use crate::media::{Candidate, Metadata, Resolution, TitleId, resolve};

impl Database {
    /// Resolve a fresh provider result under a write lock so concurrent imports
    /// cannot create competing identities. Matching only adds safe aliases.
    ///
    /// # Errors
    /// Fails for a reused provisional ID, invalid stored data or database errors.
    pub async fn resolve_or_insert(&self, title: &Title) -> Result<Resolution> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let result = resolve_title(&mut tx, title).await?;
        tx.commit().await?;
        Ok(result)
    }

    /// Save a normalized refresh independently of identity and membership.
    ///
    /// # Errors
    /// Fails for an unknown title or database errors.
    pub async fn update_metadata(&self, id: TitleId, data: &Metadata) -> Result<()> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        super::lookup_item(&mut tx, id).await?;
        metadata::write(&mut tx, &id.to_string(), data).await?;
        tx.commit().await?;
        self.jobs_changed.notify_one();
        Ok(())
    }
}

pub(super) async fn resolve_title(db: &mut SqliteConnection, title: &Title) -> Result<Resolution> {
    let matches = candidates(&mut *db, title).await?;
    let result = resolve(title, &matches);

    match result {
        Resolution::Created(_) => {
            if !matches.is_empty() {
                tracing::warn!("external identifier spans different kinds or audiences");
            }
            insert_title(&mut *db, title).await?;
        }
        Resolution::Matched(id) => {
            write_ids(&mut *db, &id.to_string(), &title.external_ids).await?;
        }
        Resolution::Ambiguous => {
            tracing::warn!(
                candidates = matches.len(),
                "conflicting external identifiers"
            );
        }
    }

    Ok(result)
}

async fn candidates(db: &mut SqliteConnection, title: &Title) -> Result<Vec<Candidate>> {
    let mut found = BTreeMap::new();
    for external in &title.external_ids {
        let system = external.system();
        let value = external.value();
        let rows = sqlx::query!(
            "SELECT t.id, t.kind, t.audience FROM external_ids e
             JOIN titles t ON t.id = e.title_id WHERE e.system = ? AND e.value = ?",
            system,
            value
        )
        .fetch_all(&mut *db)
        .await?;

        for row in rows {
            found.insert(row.id, (row.kind, row.audience));
        }
    }

    let mut matches = Vec::with_capacity(found.len());
    for (id, (kind, audience)) in found {
        matches.push(Candidate {
            item: types::item(&id, &kind)?,
            audience: types::parse_audience(&audience)?,
            ids: read_ids(db, &id).await?,
        });
    }
    Ok(matches)
}

async fn insert_title(db: &mut SqliteConnection, title: &Title) -> Result<()> {
    let id = title.item.id().to_string();
    let kind = types::kind(title.item);
    let audience = types::audience(title.audience);

    sqlx::query!(
        "INSERT INTO titles (id, kind, audience, anime) VALUES (?, ?, ?, ?)",
        id,
        kind,
        audience,
        title.anime
    )
    .execute(&mut *db)
    .await?;

    metadata::write(db, &id, &title.metadata).await?;
    write_ids(db, &id, &title.external_ids).await
}
