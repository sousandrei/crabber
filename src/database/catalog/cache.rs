use std::collections::{BTreeMap, BTreeSet};

use super::{Database, Result, types};
use crate::media::{ExternalId, Metadata, ReleaseDates, Title, TitleId};

impl Database {
    pub(crate) async fn discovery_cache(&self, scope: &str) -> Result<Option<(i64, String)>> {
        let row = sqlx::query!(
            "SELECT refreshed_at, results FROM discovery_cache WHERE scope = ?",
            scope
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|r| (r.refreshed_at, r.results)))
    }

    pub(crate) async fn save_discovery(&self, scope: &str, at: i64, results: &str) -> Result<()> {
        sqlx::query!(
            "INSERT INTO discovery_cache(scope, refreshed_at, results) VALUES (?, ?, ?)
             ON CONFLICT(scope) DO UPDATE SET refreshed_at = excluded.refreshed_at,
             results = excluded.results",
            scope,
            at,
            results
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub(crate) async fn primary_anime_id(&self, id: TitleId) -> Result<Option<String>> {
        let mut conn = self.pool.acquire().await?;
        super::anime::primary(&mut conn, &id.to_string()).await
    }

    /// Resolve a whole result page against one catalog snapshot. Search entries
    /// retain order and identity while detail refreshes can improve their fields.
    pub(crate) async fn discovery_titles(
        &self,
        ids: &BTreeSet<TitleId>,
    ) -> Result<BTreeMap<TitleId, Title>> {
        if ids.is_empty() {
            return Ok(BTreeMap::new());
        }

        let keys = serde_json::to_string(&ids.iter().map(ToString::to_string).collect::<Vec<_>>())?;
        let rows = sqlx::query!(
            r#"SELECT t.id, t.kind, t.audience, t.anime,
                 m.title, m.original_title, m.original_language, m.synopsis, m.year,
                 m.runtime_seconds, m.rating, m.poster, m.background, m.theatrical,
                 m.digital, m.physical, m.aired, m.released,
                 (SELECT json_group_array(json_array(e.system,e.value))
                   FROM external_ids e WHERE e.title_id=t.id) AS "aliases!: String"
               FROM titles t JOIN title_metadata m ON t.id=m.title_id
               WHERE t.id IN (SELECT value FROM json_each(?))"#,
            keys
        )
        .fetch_all(&self.pool)
        .await?;

        let mut titles = BTreeMap::new();
        for row in rows {
            let item = types::item(&row.id, &row.kind)?;
            let aliases: Vec<(&str, &str)> = serde_json::from_str(&row.aliases)?;
            let external_ids = aliases
                .into_iter()
                .map(|(system, value)| ExternalId::new(system, value))
                .collect::<std::result::Result<_, _>>()?;
            let metadata = Metadata {
                title: row.title,
                original_title: row.original_title,
                original_language: row.original_language,
                synopsis: row.synopsis,
                year: row.year.map(i32::try_from).transpose()?,
                runtime_seconds: row.runtime_seconds.map(u32::try_from).transpose()?,
                rating: row.rating,
                poster: row.poster,
                background: row.background,
                releases: ReleaseDates {
                    theatrical: row.theatrical,
                    digital: row.digital,
                    physical: row.physical,
                    aired: row.aired,
                    released: row.released,
                },
            };
            titles.insert(
                item.id(),
                Title {
                    item,
                    audience: types::parse_audience(&row.audience)?,
                    anime: row.anime,
                    metadata,
                    external_ids,
                },
            );
        }
        Ok(titles)
    }
}
