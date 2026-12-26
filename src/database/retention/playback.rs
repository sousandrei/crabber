use super::Database;
use sqlx::SqliteConnection;

pub(crate) struct Unit {
    pub title_id: String,
    pub requested_by: Option<String>,
    pub completed_at: i64,
    pub expires_at: Option<i64>,
    pub torrent_id: Option<String>,
    pub bytes: Option<i64>,
    pub stamp: Option<String>,
}

impl Database {
    pub(crate) async fn removal_guard(&self, job: &str) -> sqlx::Result<Option<String>> {
        Ok(sqlx::query_scalar!(
            "SELECT playback_guard FROM torrent_removals WHERE job_id=?1
            UNION ALL SELECT playback_guard FROM nzb_jobs WHERE id=?1",
            job
        )
        .fetch_optional(&self.pool)
        .await?
        .flatten())
    }

    pub(super) async fn queue_retention(
        tx: &mut SqliteConnection,
        title: &str,
    ) -> sqlx::Result<()> {
        sqlx::query!(
            "INSERT OR REPLACE INTO scheduled_jobs(kind,scope,scheduled_at,next_run)
             SELECT 'retention',coalesce(torrent_id,nzb_id),unixepoch(),unixepoch()
             FROM retention_units WHERE title_id=? AND expires_at IS NOT NULL",
            title
        )
        .execute(tx)
        .await?;
        Ok(())
    }

    pub(crate) async fn playback_changed(&self, item: &str) -> sqlx::Result<()> {
        let changed = sqlx::query!(
            "INSERT OR REPLACE INTO scheduled_jobs(kind,scope,scheduled_at,next_run)
             SELECT 'retention',coalesce(torrent_id,nzb_id),unixepoch(),unixepoch()
             FROM retention_units JOIN jellyfin_items USING(title_id)
             WHERE item_id=? AND expires_at IS NOT NULL",
            item
        )
        .execute(&self.pool)
        .await?;
        if changed.rows_affected() > 0 {
            self.jobs_changed.notify_one();
        }
        Ok(())
    }

    pub(crate) async fn cleanup_jobs(&self, audience: &str) -> sqlx::Result<Vec<String>> {
        sqlx::query_scalar!(
            r#"SELECT coalesce(torrent_id,nzb_id) AS "job!: String"
               FROM retention_units r JOIN titles t ON t.id=r.title_id
               GROUP BY coalesce(torrent_id,nzb_id)
               HAVING count(expires_at)=count(*) AND min(t.audience=?1)=1"#,
            audience
        )
        .fetch_all(&self.pool)
        .await
    }

    pub(crate) async fn retention_units(&self, job: &str) -> sqlx::Result<Vec<Unit>> {
        sqlx::query_as!(
            Unit,
            r#"SELECT r.title_id,a.requested_by,r.completed_at,r.expires_at,r.torrent_id,
                f.bytes AS "bytes?",n.stamp AS "stamp?"
               FROM retention_units r JOIN acquisition_titles a USING(title_id)
               LEFT JOIN torrent_jobs t ON t.id=r.torrent_id
               LEFT JOIN torrent_files f ON f.hash=t.hash AND f.title_id=r.title_id
               LEFT JOIN nzb_titles n ON n.job_id=r.nzb_id AND n.title_id=r.title_id
               WHERE r.torrent_id=?1 OR r.nzb_id=?1 ORDER BY r.title_id"#,
            job
        )
        .fetch_all(&self.pool)
        .await
    }

    pub(crate) async fn record_history(
        &self,
        job: &str,
        history: &[(String, Option<i64>)],
    ) -> sqlx::Result<Option<i64>> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let mut last = None;
        for (id, watched) in history {
            let result=sqlx::query!(
                "UPDATE retention_units SET watched_at=? WHERE title_id=? AND coalesce(torrent_id,nzb_id)=?",watched,id,job
            ).execute(&mut *tx).await?;
            if result.rows_affected() != 1 {
                return Ok(None);
            }
            self.recalculate(&mut tx, id).await?;
            let deadline = sqlx::query_scalar!(
                "SELECT expires_at FROM retention_units WHERE title_id=?",
                id
            )
            .fetch_one(&mut *tx)
            .await?;
            let Some(deadline) = deadline else {
                return Ok(None);
            };
            last = Some(last.map_or(deadline, |old: i64| old.max(deadline)));
        }
        tx.commit().await?;
        Ok(last)
    }
}
