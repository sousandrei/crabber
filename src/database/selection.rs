use super::Database;
use crate::media::{CollectionId, MediaId};

impl Database {
    pub(crate) async fn next_air_date(&self, request: &str) -> sqlx::Result<Option<i64>> {
        sqlx::query_scalar!(
            r#"SELECT MIN(unixepoch(m.aired)) AS "due?: i64"
            FROM acquisition_titles a JOIN title_metadata m USING(title_id)
            WHERE a.acquisition_id=? AND m.aired>date('now')"#,
            request
        )
        .fetch_one(&self.pool)
        .await
    }

    // Refuse ambiguous numbering instead of downloading a different episode.
    pub(crate) async fn episode_parent(
        &self,
        id: MediaId,
    ) -> sqlx::Result<Option<(CollectionId, u32, u32)>> {
        let key = id.to_string();
        let rows = sqlx::query!(
            "SELECT s.parent_id, s.position AS season, e.position AS episode
            FROM memberships e
            JOIN memberships s ON s.member_id=e.parent_id
            JOIN titles t ON t.id=s.parent_id
            WHERE e.member_id=? AND t.kind='series' LIMIT 2",
            key
        )
        .fetch_all(&self.pool)
        .await?;
        let [row] = rows.as_slice() else {
            return Ok(None);
        };
        Ok(
            match (
                row.parent_id.parse(),
                row.season.and_then(|v| u32::try_from(v).ok()),
                row.episode.and_then(|v| u32::try_from(v).ok()),
            ) {
                (Ok(id), Some(s), Some(e)) => Some((id, s, e)),
                _ => None,
            },
        )
    }

    pub(crate) async fn selection_scope(&self, id: &str) -> sqlx::Result<Vec<String>> {
        sqlx::query_scalar!(
            "SELECT title_id FROM acquisition_titles WHERE acquisition_id=? ORDER BY title_id",
            id
        )
        .fetch_all(&self.pool)
        .await
    }
}
