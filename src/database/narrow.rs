use super::Database;
use crate::{acquisition::Request, media::MediaId};
use sqlx::{Error, SqliteConnection};
use std::collections::BTreeSet;

impl Database {
    // Replace the intent and queue cleanup in the same transaction. The new
    // search cannot run against the old files while the transfer is removing.
    pub(crate) async fn narrow_selection(
        &self,
        id: &str,
        download: Option<&str>,
        confirmed: &[MediaId],
        retained: &[MediaId],
    ) -> sqlx::Result<bool> {
        let keep: BTreeSet<_> = retained.iter().copied().collect();
        if keep.is_empty()
            || keep.len() != retained.len()
            || keep.len() >= confirmed.len()
            || !keep.iter().all(|item| confirmed.contains(item))
        {
            return Ok(false);
        }
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let mut expected: Vec<_> = confirmed.iter().map(ToString::to_string).collect();
        expected.sort_unstable();
        let actual = sqlx::query_scalar!(
            "SELECT title_id FROM acquisition_titles WHERE acquisition_id=? ORDER BY title_id",
            id
        )
        .fetch_all(&mut *tx)
        .await?;
        if expected != actual || !queue_pack(&mut tx, id, download, &expected).await? {
            return Ok(false);
        }

        let raw = sqlx::query_scalar!("SELECT request FROM acquisitions WHERE id=?", id)
            .fetch_one(&mut *tx)
            .await?;
        let mut request: Request =
            serde_json::from_str(&raw).map_err(|e| Error::Decode(e.into()))?;
        request.titles.retain(|(title, _)| keep.contains(title));
        if request.query.season.is_none() || request.titles.len() != keep.len() {
            return Ok(false);
        }
        request.query.episode = match request.titles.as_slice() {
            [(_, episode)] => *episode,
            _ => None,
        };
        request.allow_pack = false;

        let next = uuid::Uuid::now_v7().to_string();
        let spec = serde_json::to_string(&request).map_err(|e| Error::Decode(e.into()))?;
        sqlx::query!(
            "INSERT INTO acquisitions(id, request, progress) VALUES (?,?,'{}')",
            next,
            spec
        )
        .execute(&mut *tx)
        .await?;
        for title in keep {
            let key = title.to_string();
            sqlx::query!(
                "UPDATE acquisition_titles SET acquisition_id=? WHERE title_id=?",
                next,
                key
            )
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query!("DELETE FROM wanted_media WHERE title_id IN (SELECT title_id FROM acquisition_titles WHERE acquisition_id=?)",id).execute(&mut *tx).await?;
        sqlx::query!("DELETE FROM acquisitions WHERE id=?", id)
            .execute(&mut *tx)
            .await?;
        if download.is_none() {
            schedule(&mut tx, "acquisition", &next).await?;
        }
        tx.commit().await?;
        self.jobs_changed.notify_one();
        Ok(true)
    }

    pub(super) async fn wake_retained(tx: &mut SqliteConnection, job: &str) -> sqlx::Result<()> {
        sqlx::query!(
            "INSERT OR REPLACE INTO scheduled_jobs(kind,scope,scheduled_at,next_run)
            SELECT DISTINCT 'acquisition',acquisition_id,unixepoch(),unixepoch()
            FROM acquisition_titles WHERE title_id IN (
                SELECT title_id FROM nzb_titles WHERE job_id=?1
                UNION SELECT title_id FROM torrent_files JOIN torrent_jobs USING(hash) WHERE id=?1
            )",
            job
        )
        .execute(tx)
        .await?;
        Ok(())
    }
}

async fn schedule(tx: &mut SqliteConnection, kind: &str, key: &str) -> sqlx::Result<()> {
    sqlx::query!("INSERT OR REPLACE INTO scheduled_jobs(kind,scope,scheduled_at,next_run) VALUES (?,?,unixepoch(),unixepoch())",kind,key).execute(tx).await?;
    Ok(())
}

async fn queue_pack(
    tx: &mut SqliteConnection,
    id: &str,
    download: Option<&str>,
    expected: &[String],
) -> sqlx::Result<bool> {
    let Some(job) = download else {
        let owned = sqlx::query_scalar!(
            "SELECT title_id FROM acquisition_titles WHERE acquisition_id=? AND title_id IN (
          SELECT title_id FROM nzb_titles UNION ALL SELECT title_id FROM torrent_files) LIMIT 1",
            id
        )
        .fetch_optional(tx)
        .await?;
        return Ok(owned.is_none());
    };
    if let Some(hash) = sqlx::query_scalar!(
        "SELECT hash FROM torrent_jobs WHERE id=? AND stage != 'pending'",
        job
    )
    .fetch_optional(&mut *tx)
    .await?
    {
        let files = sqlx::query_scalar!(
            r#"SELECT title_id AS "title_id!" FROM torrent_files
            WHERE hash=? AND title_id IS NOT NULL ORDER BY title_id"#,
            hash
        )
        .fetch_all(&mut *tx)
        .await?;
        if files != expected {
            return Ok(false);
        }
        let created = sqlx::query!(
            "INSERT OR IGNORE INTO torrent_removals(job_id) VALUES (?)",
            job
        )
        .execute(&mut *tx)
        .await?;
        if created.rows_affected() != 1 {
            return Ok(false);
        }
        sqlx::query!("DELETE FROM torrent_recovery WHERE job_id=?", job)
            .execute(&mut *tx)
            .await?;
        schedule(tx, "torrent_ownership", &hash).await?;
    } else {
        let files = sqlx::query_scalar!(
            "SELECT title_id FROM nzb_titles WHERE job_id=? ORDER BY title_id",
            job
        )
        .fetch_all(&mut *tx)
        .await?;
        if files != expected {
            return Ok(false);
        }
        let changed = sqlx::query!(
            "UPDATE nzb_jobs SET removing=1 WHERE id=? AND client_id IS NOT NULL AND removing=0",
            job
        )
        .execute(&mut *tx)
        .await?;
        if changed.rows_affected() != 1 {
            return Ok(false);
        }
        schedule(tx, "sabnzbd", job).await?;
    }
    Ok(true)
}
