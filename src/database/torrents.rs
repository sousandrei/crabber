use super::Database;
use crate::media::MediaId;

#[derive(Clone, Copy, PartialEq, Eq, Debug, sqlx::Type)]
#[sqlx(rename_all = "lowercase")]
pub(crate) enum Stage {
    Pending,
    Stopped,
    Managed,
}

#[derive(Clone)]
pub(crate) struct Job {
    pub id: String,
    pub hash: String,
    pub stage: Stage,
    pub incomplete: String,
    pub completed: String,
}

pub(crate) struct File {
    pub stamp: Option<String>,
    pub path: String,
    pub bytes: i64,
    // Keep skipped files for verification, without claiming their contents.
    pub title: Option<MediaId>,
}

impl Database {
    pub(crate) async fn reserve_torrent(&self, job: &Job, files: &[File]) -> sqlx::Result<bool> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let created = sqlx::query!(
            "INSERT INTO torrent_jobs(hash,id,stage,incomplete,completed)
             VALUES (?,?,'pending',?,?) ON CONFLICT(hash) DO NOTHING",
            job.hash,
            job.id,
            job.incomplete,
            job.completed
        )
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if created == 0 {
            tx.rollback().await?;
            return Ok(false);
        }

        for (index, file) in files.iter().enumerate() {
            let index = i64::try_from(index)
                .map_err(|_| sqlx::Error::Protocol("invalid file index".into()))?;
            let title = file.title.map(String::from);
            if sqlx::query_scalar!("SELECT job_id FROM nzb_titles WHERE title_id=?", title)
                .fetch_optional(&mut *tx)
                .await?
                .is_some()
            {
                return Ok(false);
            }
            sqlx::query!(
                "INSERT INTO torrent_files(hash,file_index,path,bytes,title_id) VALUES (?,?,?,?,?)",
                job.hash,
                index,
                file.path,
                file.bytes,
                title
            )
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query!(
            "INSERT OR IGNORE INTO wanted_media SELECT title_id FROM torrent_files
            WHERE hash=? AND title_id IS NOT NULL",
            job.hash
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(true)
    }

    pub(crate) async fn torrent_hashes(&self) -> sqlx::Result<Vec<String>> {
        sqlx::query_scalar!("SELECT hash FROM torrent_jobs")
            .fetch_all(&self.pool)
            .await
    }

    pub(crate) async fn torrent(&self, hash: &str) -> sqlx::Result<Option<Job>> {
        sqlx::query_as!(
            Job,
            r#"SELECT id,hash,stage AS "stage: Stage",incomplete,completed
            FROM torrent_jobs WHERE hash=?"#,
            hash
        )
        .fetch_optional(&self.pool)
        .await
    }

    pub(crate) async fn torrent_files(&self, id: &str) -> sqlx::Result<Vec<File>> {
        let rows = sqlx::query!(
            "SELECT f.file_index,f.path,f.bytes,f.title_id,f.stamp FROM torrent_files f
             JOIN torrent_jobs j ON j.hash=f.hash WHERE j.id=? ORDER BY f.file_index",
            id
        )
        .fetch_all(&self.pool)
        .await?;
        rows.into_iter()
            .enumerate()
            .map(|(index, row)| {
                if usize::try_from(row.file_index) != Ok(index) {
                    return Err(sqlx::Error::Protocol("incomplete torrent manifest".into()));
                }
                let title = row
                    .title_id
                    .map(|value| value.parse())
                    .transpose()
                    .map_err(|_| sqlx::Error::Protocol("invalid torrent title ID".into()))?;
                Ok(File {
                    stamp: row.stamp,
                    path: row.path,
                    bytes: row.bytes,
                    title,
                })
            })
            .collect()
    }

    pub(crate) async fn advance_torrent(&self, job: &Job, next: Stage) -> sqlx::Result<bool> {
        let result = sqlx::query!(
            "UPDATE torrent_jobs SET stage=? WHERE id=? AND stage=?",
            next as Stage,
            job.id,
            job.stage as Stage
        )
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() == 1)
    }

    pub(crate) async fn cancel_pending_torrent(&self, id: &str) -> sqlx::Result<()> {
        sqlx::query!(
            "DELETE FROM torrent_jobs WHERE id=? AND stage='pending'",
            id
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
