use super::Database;

/// All deadlines are measured in active seconds since the last byte change.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Checkpoint {
    pub remaining: i64,
    pub idle_seconds: i64,
    pub scarce_since: Option<i64>,
    pub recovered_at: Option<i64>,
    pub retry_at: Option<i64>,
    pub attempts: i64,
}

impl Database {
    pub(crate) async fn torrent_checkpoint(&self, id: &str) -> sqlx::Result<Option<Checkpoint>> {
        sqlx::query_as!(
            Checkpoint,
            "SELECT remaining, idle_seconds, scarce_since, recovered_at, retry_at, attempts
             FROM torrent_recovery WHERE job_id = ?",
            id
        )
        .fetch_optional(&self.pool)
        .await
    }

    pub(crate) async fn save_checkpoint(&self, id: &str, value: &Checkpoint) -> sqlx::Result<()> {
        sqlx::query!(
            "INSERT INTO torrent_recovery(job_id, remaining, idle_seconds, scarce_since, recovered_at, retry_at, attempts)
             SELECT id, ?, ?, ?, ?, ?, ? FROM torrent_jobs WHERE id = ? AND stage = 'managed'
             AND NOT EXISTS (SELECT 1 FROM torrent_removals WHERE job_id=torrent_jobs.id)
             ON CONFLICT(job_id) DO UPDATE SET remaining = excluded.remaining,
             idle_seconds = excluded.idle_seconds, scarce_since = excluded.scarce_since,
             recovered_at = excluded.recovered_at,
             retry_at = excluded.retry_at, attempts = excluded.attempts",
             value.remaining, value.idle_seconds, value.scarce_since, value.recovered_at, value.retry_at, value.attempts, id
        ).execute(&self.pool).await?;
        Ok(())
    }

    pub(crate) async fn clear_checkpoint(&self, id: &str) -> sqlx::Result<()> {
        sqlx::query!("DELETE FROM torrent_recovery WHERE job_id = ?", id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
