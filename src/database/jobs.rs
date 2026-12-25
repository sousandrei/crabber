use super::Database;

pub(crate) struct Job {
    pub kind: String,
    pub scope: String,
    pub revision: i64,
    pub scheduled_at: i64,
    pub next_run: i64,
    pub interval_seconds: Option<i64>,
    pub failures: i64,
}

impl Database {
    pub(crate) async fn schedule_job(
        &self,
        kind: &str,
        scope: &str,
        due: i64,
        interval: Option<i64>,
        replace: bool,
    ) -> sqlx::Result<()> {
        // Replacing a schedule allocates a fresh revision, even after cancel and recreate.
        sqlx::query!(
            "INSERT OR REPLACE INTO scheduled_jobs
                (kind, scope, scheduled_at, next_run, interval_seconds)
             SELECT ?1, ?2, ?3, ?3, ?4
             WHERE ?5 OR NOT EXISTS (
                 SELECT 1 FROM scheduled_jobs WHERE kind = ?1 AND scope = ?2
             )",
            kind,
            scope,
            due,
            interval,
            replace
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub(crate) async fn cancel_job(&self, kind: &str, scope: &str) -> sqlx::Result<()> {
        sqlx::query!(
            "DELETE FROM scheduled_jobs WHERE kind = ? AND scope = ?",
            kind,
            scope
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub(crate) async fn upcoming_jobs(&self, limit: i64) -> sqlx::Result<Vec<Job>> {
        sqlx::query_as!(
            Job,
            r#"SELECT revision AS "revision!", kind, scope, scheduled_at, next_run,
                      interval_seconds, failures
               FROM scheduled_jobs ORDER BY next_run, revision LIMIT ?"#,
            limit
        )
        .fetch_all(&self.pool)
        .await
    }

    pub(crate) async fn finish_job(&self, revision: i64, next: Option<i64>) -> sqlx::Result<()> {
        if let Some(next) = next {
            sqlx::query!(
                "UPDATE scheduled_jobs SET scheduled_at = ?1, next_run = ?1, failures = 0
                 WHERE revision = ?2",
                next,
                revision
            )
            .execute(&self.pool)
            .await?;
        } else {
            sqlx::query!("DELETE FROM scheduled_jobs WHERE revision = ?", revision)
                .execute(&self.pool)
                .await?;
        }
        Ok(())
    }

    pub(crate) async fn retry_job(&self, revision: i64, retry: i64) -> sqlx::Result<()> {
        sqlx::query!(
            "UPDATE scheduled_jobs SET next_run = ?, failures = failures + 1 WHERE revision = ?",
            retry,
            revision
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
