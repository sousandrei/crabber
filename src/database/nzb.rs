mod swap;
use super::Database;
use crate::media::MediaId;
pub(crate) use swap::Swap;

pub(crate) struct Job {
    pub id: String,
    pub client_id: Option<String>,
    pub state: String,
    pub removing: bool,
}

#[derive(Clone, serde::Deserialize)]
pub(crate) struct Title {
    pub id: MediaId,
    pub season: Option<u32>,
    pub episode: Option<u32>,
    pub output: Option<String>,
    pub stamp: Option<String>,
}

impl Database {
    pub(crate) async fn reserve_nzb(&self, id: &str, titles: &[Title]) -> sqlx::Result<bool> {
        self.reserve_pack(id, titles, None).await
    }
    pub(crate) async fn reserve_pack(
        &self,
        id: &str,
        titles: &[Title],
        swap: Option<&Swap>,
    ) -> sqlx::Result<bool> {
        let plan = swap
            .map(serde_json::to_string)
            .transpose()
            .map_err(|e| sqlx::Error::Decode(e.into()))?;
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        sqlx::query!(
            "INSERT INTO nzb_jobs(id,state,pack_plan) VALUES (?,'Submitting',?)",
            id,
            plan
        )
        .execute(&mut *tx)
        .await?;
        for title in titles {
            let key = title.id.to_string();
            let season = title.season.map(i64::from);
            let episode = title.episode.map(i64::from);
            let saved = sqlx::query!(
                "INSERT OR IGNORE INTO nzb_titles(job_id,title_id,season,episode)
            SELECT ?,?,?,? WHERE NOT EXISTS (SELECT 1 FROM torrent_files WHERE title_id=?)",
                id,
                key,
                season,
                episode,
                key
            )
            .execute(&mut *tx)
            .await?;
            if saved.rows_affected() != 1 {
                return Ok(false);
            }
            sqlx::query!("INSERT OR IGNORE INTO wanted_media VALUES (?)", key)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(true)
    }

    pub(crate) async fn nzb_ids(&self) -> sqlx::Result<Vec<String>> {
        sqlx::query_scalar!("SELECT id FROM nzb_jobs")
            .fetch_all(&self.pool)
            .await
    }

    pub(crate) async fn nzb_job(&self, id: &str) -> sqlx::Result<Option<Job>> {
        sqlx::query_as!(
            Job,
            r#"SELECT id,client_id,state,removing AS "removing: bool" FROM nzb_jobs WHERE id=?"#,
            id
        )
        .fetch_optional(&self.pool)
        .await
    }

    pub(crate) async fn nzb_titles(&self, id: &str) -> sqlx::Result<Vec<Title>> {
        let rows=sqlx::query!("SELECT title_id,season,episode,output,stamp FROM nzb_titles WHERE job_id=? ORDER BY title_id",id).fetch_all(&self.pool).await?;
        if rows.is_empty()
            && let Some(raw) =
                sqlx::query_scalar!("SELECT retired_title FROM nzb_jobs WHERE id=?", id)
                    .fetch_optional(&self.pool)
                    .await?
                    .flatten()
        {
            return Ok(vec![
                serde_json::from_str(&raw).map_err(|e| sqlx::Error::Decode(e.into()))?,
            ]);
        }
        rows.into_iter()
            .map(|row| {
                let invalid = || sqlx::Error::Protocol("invalid NZB selection".into());
                Ok(Title {
                    id: row.title_id.parse().map_err(|_| invalid())?,
                    season: row
                        .season
                        .map(u32::try_from)
                        .transpose()
                        .map_err(|_| invalid())?,
                    episode: row
                        .episode
                        .map(u32::try_from)
                        .transpose()
                        .map_err(|_| invalid())?,
                    output: row.output,
                    stamp: row.stamp,
                })
            })
            .collect()
    }

    pub(crate) async fn verification_titles(&self, id: &str) -> sqlx::Result<Vec<Title>> {
        let mut titles = self.nzb_titles(id).await?;
        if let Some(raw) = sqlx::query_scalar!(
            "SELECT pack_plan FROM nzb_jobs WHERE id=? AND removing=0",
            id
        )
        .fetch_optional(&self.pool)
        .await?
        .flatten()
        {
            serde_json::from_str::<Swap>(&raw)
                .map_err(|e| sqlx::Error::Decode(e.into()))?
                .extend(&mut titles)?;
        }
        Ok(titles)
    }

    pub(crate) async fn update_nzb(
        &self,
        id: &str,
        remote: &str,
        state: &str,
        outputs: &[Title],
    ) -> sqlx::Result<()> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let result=sqlx::query!("UPDATE nzb_jobs SET client_id=?,state=? WHERE id=? AND (client_id IS NULL OR client_id=?)",remote,state,id,remote).execute(&mut *tx).await?;
        if result.rows_affected() != 1 {
            return Err(sqlx::Error::RowNotFound);
        }
        if state == "Completed"
            && let Some(raw) = sqlx::query_scalar!(
                "SELECT pack_plan FROM nzb_jobs WHERE id=? AND removing=0",
                id
            )
            .fetch_optional(&mut *tx)
            .await?
            .flatten()
        {
            serde_json::from_str::<Swap>(&raw)
                .map_err(|e| sqlx::Error::Decode(e.into()))?
                .promote(&mut tx, id, outputs)
                .await?;
        }
        for title in outputs {
            if state == "Completed" && title.stamp.is_some() && title.output.is_some() {
                self.record_completion(&mut tx, &title.id.to_string(), None, Some(id))
                    .await?;
            }
            if let Some(root) = self.library.get().and_then(|l| l.nzb.as_ref())
                && let Some(file) = &title.output
            {
                self.queue_library(&mut tx, root, file, title.id, jellyfin::Update::Created)
                    .await?;
            }
            let key = title.id.to_string();
            let result=sqlx::query!("UPDATE nzb_titles SET output=?,stamp=? WHERE job_id=? AND title_id=? AND output IS NULL",title.output,title.stamp,id,key).execute(&mut *tx).await?;
            if result.rows_affected() != 1 {
                return Err(sqlx::Error::RowNotFound);
            }
        }
        tx.commit().await?;
        self.jobs_changed.notify_one();
        Ok(())
    }

    pub(crate) async fn remove_nzb(
        &self,
        id: &str,
        confirmed: &[MediaId],
        guard: Option<&str>,
    ) -> sqlx::Result<bool> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let stored = sqlx::query_scalar!(
            "SELECT title_id FROM nzb_titles WHERE job_id=? ORDER BY title_id",
            id
        )
        .fetch_all(&mut *tx)
        .await?;
        let mut requested: Vec<_> = confirmed.iter().map(ToString::to_string).collect();
        requested.sort_unstable();
        if requested.is_empty() || stored != requested {
            return Ok(false);
        }
        let result = sqlx::query!(
            "UPDATE nzb_jobs SET removing=1,playback_guard=? WHERE id=? AND client_id IS NOT NULL AND removing=0",guard,
            id
        )
        .execute(&mut *tx)
        .await?;
        if result.rows_affected() != 1 {
            return Ok(false);
        }
        sqlx::query!("DELETE FROM wanted_media WHERE title_id IN (SELECT title_id FROM nzb_titles WHERE job_id=?)
            AND NOT EXISTS (SELECT 1 FROM torrent_files WHERE title_id=wanted_media.title_id)",id).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(true)
    }

    pub(crate) async fn finish_nzb(&self, id: &str) -> sqlx::Result<()> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        if let Some(root) = self.library.get().and_then(|l| l.nzb.as_ref()) {
            let files = sqlx::query!(
                "SELECT title_id, output FROM nzb_titles WHERE job_id=?1 AND output IS NOT NULL UNION ALL SELECT json_extract(retired_title,'$.id'),json_extract(retired_title,'$.output') FROM nzb_jobs WHERE id=?1 AND retired_title IS NOT NULL",
                id
            )
            .fetch_all(&mut *tx)
            .await?;
            for row in files {
                let title = row.title_id.parse().map_err(|_| sqlx::Error::RowNotFound)?;
                if let Some(file) = row.output {
                    self.queue_library(&mut tx, root, &file, title, jellyfin::Update::Deleted)
                        .await?;
                }
            }
        }
        Self::wake_retained(&mut tx, id).await?;
        let deleted = sqlx::query!("DELETE FROM nzb_jobs WHERE id=?", id)
            .execute(&mut *tx)
            .await?;
        if deleted.rows_affected() > 0 {
            Self::wake_waiting(&mut tx).await?;
        }
        tx.commit().await?;
        self.jobs_changed.notify_one();
        Ok(())
    }
}
