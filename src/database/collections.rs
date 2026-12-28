use super::Database;
use crate::media::CollectionId;
use sqlx::SqliteConnection;

pub(crate) struct Intent {
    pub collection_id: String,
    pub series_id: String,
    pub requested_by: String,
    pub preferences: String,
}

impl Database {
    pub(crate) async fn series_parent(&self, season: CollectionId) -> sqlx::Result<Option<String>> {
        let key = season.to_string();
        let rows = sqlx::query_scalar!(
            "SELECT m.parent_id FROM memberships m JOIN titles t ON t.id=m.parent_id
            WHERE m.member_id=? AND t.kind='series' LIMIT 2",
            key
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(match rows.as_slice() {
            [one] => Some(one.clone()),
            _ => None,
        })
    }

    pub(crate) async fn intent(&self, id: &str) -> sqlx::Result<Option<Intent>> {
        sqlx::query_as!(
            Intent,
            "SELECT collection_id,series_id,requested_by,preferences
            FROM collection_selections WHERE collection_id=?",
            id
        )
        .fetch_optional(&self.pool)
        .await
    }

    pub(crate) async fn followed_seasons(&self, series: CollectionId) -> sqlx::Result<Vec<String>> {
        let key = series.to_string();
        sqlx::query_scalar!(
            "SELECT collection_id FROM collection_selections
             WHERE series_id=? AND collection_id<>series_id ORDER BY collection_id",
            key
        )
        .fetch_all(&self.pool)
        .await
    }

    pub(crate) async fn stop_additions(&self, id: &str) -> sqlx::Result<bool> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let Some(series) = sqlx::query_scalar!(
            "DELETE FROM collection_selections WHERE collection_id=? RETURNING series_id",
            id
        )
        .fetch_optional(&mut *tx)
        .await?
        else {
            return Ok(false);
        };
        sqlx::query!(
            "DELETE FROM scheduled_jobs WHERE kind='series_refresh' AND scope=?1
            AND NOT EXISTS(SELECT 1 FROM collection_selections WHERE series_id=?1)",
            series
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(true)
    }

    // Only a new membership can produce this job. Prefer the narrower request
    // when both the season and its series were selected.
    pub(crate) async fn addition(&self, id: &str) -> sqlx::Result<Option<Intent>> {
        sqlx::query_as!(
            Intent,
            "SELECT c.collection_id,c.series_id,c.requested_by,c.preferences
            FROM scheduled_jobs j JOIN memberships e ON e.member_id=j.scope
            JOIN memberships s ON s.member_id=e.parent_id
            JOIN collection_selections c ON c.collection_id IN (s.parent_id,e.parent_id)
            WHERE j.kind='episode_added' AND j.scope=? AND c.series_id=s.parent_id
            ORDER BY c.collection_id=e.parent_id DESC LIMIT 1",
            id
        )
        .fetch_optional(&self.pool)
        .await
    }
}

pub(super) async fn start(
    tx: &mut SqliteConnection,
    intent: &Intent,
    count: usize,
) -> sqlx::Result<bool> {
    // Memberships only grow. If a provider imported more episodes while we
    // planned this selection, retry rather than losing the new members.
    let current = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM (
        SELECT m.member_id FROM memberships m
        JOIN titles child ON child.id=m.member_id JOIN titles root ON root.id=m.parent_id
        WHERE m.parent_id=?1 AND child.kind IN ('movie','episode','special','scene')
          AND child.audience=root.audience
        UNION
        SELECT e.member_id FROM memberships s JOIN memberships e ON e.parent_id=s.member_id
        JOIN titles root ON root.id=s.parent_id JOIN titles child ON child.id=e.member_id
        JOIN titles season ON season.id=s.member_id
        WHERE s.parent_id=?1 AND root.audience=child.audience AND root.audience=season.audience
    )",
        intent.collection_id
    )
    .fetch_one(&mut *tx)
    .await?;
    if usize::try_from(current).ok() != Some(count) {
        return Ok(false);
    }

    sqlx::query!(
        "INSERT OR IGNORE INTO collection_selections(collection_id,series_id,requested_by,preferences)
        VALUES(?,?,?,?)",
        intent.collection_id,intent.series_id,intent.requested_by,intent.preferences
    ).execute(&mut *tx).await?;
    sqlx::query!(
        "INSERT OR IGNORE INTO scheduled_jobs(kind,scope,scheduled_at,next_run,interval_seconds)
        VALUES('series_refresh',?,unixepoch(),unixepoch(),86400)",
        intent.series_id
    )
    .execute(tx)
    .await?;
    Ok(true)
}

pub(super) async fn still_selected(
    tx: &mut SqliteConnection,
    intent: &Intent,
    media: &str,
) -> sqlx::Result<bool> {
    let active = sqlx::query_scalar!(
        "SELECT j.revision FROM scheduled_jobs j JOIN collection_selections c ON c.collection_id=?
        WHERE j.kind='episode_added' AND j.scope=? AND c.requested_by=? AND c.preferences=?",
        intent.collection_id,
        media,
        intent.requested_by,
        intent.preferences
    )
    .fetch_optional(tx)
    .await?;
    Ok(active.is_some())
}
