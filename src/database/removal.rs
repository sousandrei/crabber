use super::{
    Database,
    torrents::{File, Job},
};
use crate::media::MediaId;

impl Database {
    // A real removal can free space. Re-run admission against the filesystem,
    // never credit estimated bytes or pull unrelated searches forward.
    pub(super) async fn wake_waiting(tx: &mut sqlx::SqliteConnection) -> sqlx::Result<()> {
        sqlx::query!(
            "INSERT OR REPLACE INTO scheduled_jobs(kind,scope,scheduled_at,next_run)
             SELECT 'acquisition',id,unixepoch(),unixepoch() FROM acquisitions
             WHERE json_type(progress,'$.shortage')='array'
             AND EXISTS (SELECT 1 FROM acquisition_titles WHERE acquisition_id=acquisitions.id)"
        )
        .execute(tx)
        .await?;

        Ok(())
    }

    pub(crate) async fn removal_pending(&self, id: &str) -> sqlx::Result<bool> {
        Ok(
            sqlx::query_scalar!("SELECT job_id FROM torrent_removals WHERE job_id=?", id)
                .fetch_optional(&self.pool)
                .await?
                .is_some(),
        )
    }

    pub(crate) async fn begin_removal(
        &self,
        id: &str,
        confirmed: &[MediaId],
        guard: Option<&str>,
    ) -> sqlx::Result<Option<String>> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let Some(hash) = sqlx::query_scalar!(
            "SELECT hash FROM torrent_jobs WHERE id=? AND stage != 'pending'",
            id
        )
        .fetch_optional(&mut *tx)
        .await?
        else {
            return Ok(None);
        };
        let titles = sqlx::query_scalar!(
            r#"SELECT title_id AS "title_id!" FROM torrent_files
            WHERE hash=? AND title_id IS NOT NULL ORDER BY title_id"#,
            hash
        )
        .fetch_all(&mut *tx)
        .await?;
        let mut requested: Vec<_> = confirmed.iter().map(ToString::to_string).collect();
        requested.sort_unstable();
        if requested.is_empty() || titles != requested {
            return Ok(None);
        }

        let new = sqlx::query!(
            "INSERT INTO torrent_removals(playback_guard,job_id) VALUES (?,?) ON CONFLICT DO NOTHING",guard,
            id
        )
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if new == 1 {
            sqlx::query!(
                "DELETE FROM wanted_media WHERE title_id IN
                (SELECT title_id FROM torrent_files WHERE hash=?) AND NOT EXISTS
                (SELECT 1 FROM nzb_titles WHERE title_id=wanted_media.title_id)",
                hash
            )
            .execute(&mut *tx)
            .await?;
            sqlx::query!("DELETE FROM torrent_recovery WHERE job_id=?", id)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(Some(hash))
    }

    pub(crate) async fn finish_torrent(
        &self,
        job: &Job,
        files: &[File],
        removing: bool,
    ) -> sqlx::Result<()> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let id = &job.id;
        if removing {
            Self::wake_retained(&mut tx, id).await?;
        }
        // An external disappearance keeps the selection and cannot acknowledge a concurrent Delete.
        let result = sqlx::query!(
            "DELETE FROM torrent_jobs WHERE id=? AND
             EXISTS (SELECT 1 FROM torrent_removals WHERE job_id=torrent_jobs.id) = ?",
            id,
            removing
        )
        .execute(&mut *tx)
        .await?;
        if result.rows_affected() == 1 {
            Self::wake_waiting(&mut tx).await?;
            for file in files {
                if let Some(title) = file.title
                    && file.stamp.is_some()
                {
                    self.queue_library(
                        &mut tx,
                        std::path::Path::new(&job.completed),
                        &file.path,
                        title,
                        jellyfin::Update::Deleted,
                    )
                    .await?;
                }
            }
        }
        tx.commit().await?;
        self.jobs_changed.notify_one();
        Ok(())
    }

    pub(crate) async fn wanted_without_transfer(&self, title: MediaId) -> sqlx::Result<bool> {
        let id = title.to_string();
        Ok(sqlx::query_scalar!(
            "SELECT title_id FROM wanted_media WHERE title_id=?
            AND NOT EXISTS (SELECT 1 FROM torrent_files WHERE title_id=wanted_media.title_id)
            AND NOT EXISTS (SELECT 1 FROM nzb_titles WHERE title_id=wanted_media.title_id)",
            id
        )
        .fetch_optional(&self.pool)
        .await?
        .is_some())
    }

    pub(crate) async fn update_manifest(&self, job: &Job, files: &[File]) -> sqlx::Result<()> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        for (index, file) in files.iter().enumerate() {
            let index = i64::try_from(index)
                .map_err(|_| sqlx::Error::Protocol("invalid file index".into()))?;
            sqlx::query!(
                "UPDATE torrent_files SET path=?, stamp=? WHERE file_index=?
                AND hash=(SELECT hash FROM torrent_jobs WHERE id=?)",
                file.path,
                file.stamp,
                index,
                job.id
            )
            .execute(&mut *tx)
            .await?;
            if let Some(title) = file.title
                && file.stamp.is_some()
            {
                self.record_completion(&mut tx, &title.to_string(), Some(&job.id), None)
                    .await?;
                self.queue_library(
                    &mut tx,
                    std::path::Path::new(&job.completed),
                    &file.path,
                    title,
                    jellyfin::Update::Created,
                )
                .await?;
            }
        }
        tx.commit().await
    }

    pub(crate) async fn shared_output(&self, job: &Job) -> sqlx::Result<bool> {
        Ok(sqlx::query_scalar!(
            "SELECT other.id FROM torrent_jobs other
            JOIN torrent_files f ON other.hash=f.hash
            JOIN torrent_files owned ON owned.hash=? AND owned.path=f.path COLLATE NOCASE
            WHERE other.completed=? COLLATE NOCASE AND other.id<>? LIMIT 1",
            job.hash,
            job.completed,
            job.id
        )
        .fetch_optional(&self.pool)
        .await?
        .is_some())
    }
}
