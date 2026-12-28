use super::{
    Database,
    collections::{self, Intent},
};
use crate::media::MediaId;

pub(crate) enum SelectionChange<'a> {
    Units,
    Manual(&'a str),
    Collection(&'a Intent, usize),
    Addition(&'a Intent, &'a str),
}

pub(crate) struct Pending {
    pub id: String,
    pub spec: String,
    pub titles: Vec<MediaId>,
}

pub(crate) struct Record {
    pub request: String,
    pub progress: String,
    pub count: i64,
}

pub(crate) struct Selection {
    pub acquisition_id: String,
    pub requested_by: Option<String>,
}

pub(crate) struct Transfer {
    pub id: String,
    pub hash: Option<String>,
    pub state: String,
}

impl Database {
    pub(crate) async fn request_for(&self, title: MediaId) -> sqlx::Result<Option<String>> {
        Ok(self.selection(title).await?.map(|s| s.acquisition_id))
    }

    pub(crate) async fn selection(&self, title: MediaId) -> sqlx::Result<Option<Selection>> {
        let key = title.to_string();
        sqlx::query_as!(
            Selection,
            "SELECT acquisition_id, requested_by FROM acquisition_titles WHERE title_id=?",
            key
        )
        .fetch_optional(&self.pool)
        .await
    }

    async fn replace_transfer(
        tx: &mut sqlx::SqliteConnection,
        id: &str,
        job: &str,
    ) -> sqlx::Result<()> {
        let torrent = sqlx::query!(
            "INSERT OR IGNORE INTO torrent_removals(job_id)
            SELECT t.id FROM torrent_jobs t
             JOIN torrent_files f USING(hash)
             JOIN acquisition_titles a USING(title_id)
             WHERE t.id=? AND t.stage='managed' AND a.acquisition_id=?",
            job,
            id
        )
        .execute(&mut *tx)
        .await?;
        let nzb = sqlx::query!(
            "UPDATE nzb_jobs SET removing=1
             WHERE id=? AND removing=0 AND state IN ('Completed','Needs replacement')
             AND EXISTS(SELECT 1 FROM nzb_titles n
             JOIN acquisition_titles a USING(title_id)
             WHERE n.job_id=? AND a.acquisition_id=?)",
            job,
            job,
            id
        )
        .execute(&mut *tx)
        .await?;
        if torrent.rows_affected() + nzb.rows_affected() != 1 {
            return Err(sqlx::Error::RowNotFound);
        }
        Ok(())
    }

    // Run before starting workers or under the dispatch lock. Both clients persist ownership before submission.
    // Preserve uncertain submissions and replacements until the client reconciles.
    pub(crate) async fn repair_reservations(&self) -> sqlx::Result<()> {
        sqlx::query!(
            "UPDATE acquisitions SET reserved=0 WHERE reserved>0 AND NOT EXISTS (
                SELECT 1 FROM acquisition_titles a
                LEFT JOIN torrent_files t USING(title_id)
                LEFT JOIN nzb_titles n USING(title_id)
                WHERE a.acquisition_id=acquisitions.id AND (t.hash IS NOT NULL OR n.job_id IS NOT NULL)
            )"
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub(crate) async fn release_space(&self, id: &str) -> sqlx::Result<()> {
        sqlx::query!(
            "UPDATE acquisitions SET reserved=0
             WHERE id=? AND reserved>0",
            id
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub(crate) async fn save_progress(&self, id: &str, state: &str) -> sqlx::Result<()> {
        sqlx::query!("UPDATE acquisitions SET progress=? WHERE id=?", state, id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    #[cfg(test)]
    pub(crate) async fn request_media(
        &self,
        id: &str,
        spec: &str,
        titles: &[MediaId],
    ) -> sqlx::Result<bool> {
        self.select_media(
            &[Pending {
                id: id.into(),
                spec: spec.into(),
                titles: titles.to_vec(),
            }],
            None,
            SelectionChange::Units,
        )
        .await
    }

    pub(crate) async fn request_defaults(&self, user: &str) -> sqlx::Result<Option<String>> {
        sqlx::query_scalar!(
            "SELECT preferences FROM request_defaults WHERE user_id=?",
            user
        )
        .fetch_optional(&self.pool)
        .await
    }

    pub(crate) async fn select_media(
        &self,
        entries: &[Pending],
        user: Option<&str>,
        change: SelectionChange<'_>,
    ) -> sqlx::Result<bool> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let defaults = match change {
            SelectionChange::Units => None,
            SelectionChange::Manual(preferences) => Some(preferences),
            SelectionChange::Collection(intent, count) => {
                if !collections::start(&mut tx, intent, count).await? {
                    return Ok(false);
                }
                Some(intent.preferences.as_str())
            }
            SelectionChange::Addition(intent, media) => {
                if !collections::still_selected(&mut tx, intent, media).await? {
                    return Ok(false);
                }
                None
            }
        };
        if let (Some(user), Some(preferences)) = (user, defaults) {
            sqlx::query!(
                "INSERT OR REPLACE INTO request_defaults(user_id,preferences) VALUES (?,?)",
                user,
                preferences
            )
            .execute(&mut *tx)
            .await?;
        }
        for entry in entries {
            if !Self::insert_selection(&mut tx, entry, user).await? {
                return Ok(false);
            }
        }
        tx.commit().await?;
        self.jobs_changed.notify_one();
        Ok(true)
    }

    async fn insert_selection(
        tx: &mut sqlx::SqliteConnection,
        entry: &Pending,
        user: Option<&str>,
    ) -> sqlx::Result<bool> {
        let Pending { id, spec, titles } = entry;
        sqlx::query!(
            "INSERT INTO acquisitions(id, request, progress) VALUES (?,?,'{}')",
            id,
            spec
        )
        .execute(&mut *tx)
        .await?;
        for title in titles {
            let key = title.to_string();
            // A manual selection consumes any queued addition as well. A delayed
            // worker cannot recreate the title after a later cancellation.
            sqlx::query!(
                "DELETE FROM scheduled_jobs WHERE kind='episode_added' AND scope=?",
                key
            )
            .execute(&mut *tx)
            .await?;
            sqlx::query!("INSERT OR IGNORE INTO wanted_media VALUES (?)", key)
                .execute(&mut *tx)
                .await?;
            let saved = sqlx::query!(
                "INSERT OR IGNORE INTO acquisition_titles(title_id, acquisition_id, requested_by)
            SELECT ?,?,? WHERE NOT EXISTS(SELECT 1 FROM nzb_titles WHERE title_id=?)
            AND NOT EXISTS(SELECT 1 FROM torrent_files WHERE title_id=?)",
                key,
                id,
                user,
                key,
                key
            )
            .execute(&mut *tx)
            .await?;
            if saved.rows_affected() != 1 {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Move the entire still-pending selection to independent jobs, or none of it.
    pub(crate) async fn split_season(
        &self,
        parent: &str,
        progress: &str,
        episodes: &[(MediaId, String, String)],
    ) -> sqlx::Result<bool> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        for (title, child, spec) in episodes {
            let key = title.to_string();
            sqlx::query!(
                "INSERT INTO acquisitions(id, request, progress) VALUES (?,?,'{}')",
                child,
                spec
            )
            .execute(&mut *tx)
            .await?;
            let changed = sqlx::query!(
                "UPDATE acquisition_titles SET acquisition_id=?1
                 WHERE title_id=?2 AND acquisition_id=?3
                   AND NOT EXISTS(SELECT 1 FROM nzb_titles WHERE title_id=?2)
                   AND NOT EXISTS(SELECT 1 FROM torrent_files WHERE title_id=?2)",
                child,
                key,
                parent
            )
            .execute(&mut *tx)
            .await?;
            if changed.rows_affected() != 1 {
                return Ok(false);
            }
        }
        sqlx::query!(
            "UPDATE acquisitions SET reserved=0, progress=? WHERE id=?",
            progress,
            parent
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(true)
    }

    pub(crate) async fn requests(&self) -> sqlx::Result<Vec<String>> {
        sqlx::query_scalar!("SELECT id FROM acquisitions")
            .fetch_all(&self.pool)
            .await
    }

    pub(crate) async fn acquisition(&self, id: &str) -> sqlx::Result<Option<Record>> {
        sqlx::query_as!(
            Record,
            r#"SELECT request, progress,
                      (SELECT COUNT(*) FROM acquisition_titles WHERE acquisition_id=?) AS "count!: i64"
                 FROM acquisitions WHERE id=?"#,
            id,
            id
        )
        .fetch_optional(&self.pool)
        .await
    }

    pub(crate) async fn current_transfer(&self, id: &str) -> sqlx::Result<Option<Transfer>> {
        sqlx::query_as!(
            Transfer,
            r#"SELECT t.id AS "id!", t.hash AS "hash?",
                      CASE WHEN r.job_id IS NOT NULL THEN 'Removing' ELSE t.stage END AS "state!"
             FROM acquisition_titles a
             JOIN torrent_files f USING(title_id)
             JOIN torrent_jobs t USING(hash)
             LEFT JOIN torrent_removals r ON r.job_id=t.id
             WHERE a.acquisition_id=? AND (r.job_id IS NULL OR NOT EXISTS(SELECT 1 FROM nzb_titles n WHERE n.title_id=f.title_id))
         UNION SELECT n.id, NULL, CASE WHEN n.removing THEN 'Removing' ELSE n.state END FROM acquisition_titles a
             JOIN nzb_titles f USING(title_id)
             JOIN nzb_jobs n ON n.id=f.job_id
             WHERE a.acquisition_id=?"#,
            id, id
        )
        .fetch_optional(&self.pool)
        .await
    }

    pub(crate) async fn reserve_space(
        &self,
        id: &str,
        bytes: i64,
        free: i64,
        progress: &str,
        replacement: Option<&str>,
    ) -> sqlx::Result<i64> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let used = sqlx::query_scalar!(
            r#"SELECT COALESCE(SUM(reserved),0) AS "used!: i64"
                 FROM acquisitions WHERE id!=?
                  AND EXISTS(SELECT 1 FROM acquisition_titles WHERE acquisition_id=acquisitions.id)"#,
            id
        )
        .fetch_one(&mut *tx)
        .await?;
        let available = free.saturating_sub(used).max(0);
        if bytes <= available {
            if let Some(job) = replacement {
                Self::replace_transfer(&mut tx, id, job).await?;
            }
            let changed = sqlx::query!(
                "UPDATE acquisitions SET reserved=?,progress=?
             WHERE id=?
             AND EXISTS(SELECT 1 FROM acquisition_titles
             WHERE acquisition_id=?)",
                bytes,
                progress,
                id,
                id
            )
            .execute(&mut *tx)
            .await?;
            if changed.rows_affected() == 0 {
                return Err(sqlx::Error::RowNotFound);
            }
        }
        tx.commit().await?;
        Ok(available)
    }

    pub(crate) async fn progress_bytes(&self, job: &str, left: i64) -> sqlx::Result<()> {
        sqlx::query!(
            "UPDATE acquisitions SET reserved=?
             WHERE reserved!=? AND id IN (
            SELECT a.acquisition_id FROM acquisition_titles a
             JOIN torrent_files f USING(title_id)
             JOIN torrent_jobs t USING(hash)
             WHERE t.id=?
            UNION SELECT a.acquisition_id FROM acquisition_titles a
             JOIN nzb_titles n USING(title_id)
             WHERE n.job_id=?)",
            left,
            left,
            job,
            job
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub(crate) async fn forget_request(&self, id: &str) -> sqlx::Result<()> {
        sqlx::query!(
            "DELETE FROM acquisitions
             WHERE id=?
             AND NOT EXISTS (SELECT 1 FROM acquisition_titles
             WHERE acquisition_id=?)",
            id,
            id
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub(crate) async fn cancel_request(&self, id: &str) -> sqlx::Result<bool> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let removed = sqlx::query!(
            "DELETE FROM wanted_media
             WHERE title_id IN (SELECT title_id FROM acquisition_titles
             WHERE acquisition_id=?)
             AND NOT EXISTS (SELECT 1 FROM torrent_files
             WHERE title_id=wanted_media.title_id)
             AND NOT EXISTS (SELECT 1 FROM nzb_titles
             WHERE title_id=wanted_media.title_id)",
            id
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        self.forget_request(id).await?;
        Ok(removed.rows_affected() > 0)
    }
}
