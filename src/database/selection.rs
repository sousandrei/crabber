use super::Database;
use crate::media::{CollectionId, MediaId};

pub(crate) struct DownloadScope {
    pub id: String,
    pub torrent: bool,
    pub titles: Vec<String>,
}

impl Database {
    // Resolve ownership from the file manifest. A request can split into
    // separate transfers, and a single transfer can span several seasons.
    pub(crate) async fn download_scope(
        &self,
        title: MediaId,
    ) -> sqlx::Result<Option<DownloadScope>> {
        let key = title.to_string();
        let rows = sqlx::query!(
            r#"SELECT j.id AS "job!", 1 AS "torrent!: bool", f.title_id AS "media!"
               FROM torrent_files owner
               JOIN torrent_jobs j USING(hash)
               JOIN torrent_files f USING(hash)
               WHERE owner.title_id=?1 AND f.title_id IS NOT NULL AND NOT EXISTS (SELECT 1 FROM torrent_removals r WHERE r.job_id=j.id)
               UNION ALL
               SELECT owner.job_id, 0, f.title_id
               FROM nzb_titles owner JOIN nzb_titles f USING(job_id)
               WHERE owner.title_id=?1 AND NOT EXISTS (SELECT 1 FROM nzb_jobs j WHERE j.id=owner.job_id AND j.removing=1)
               ORDER BY 3"#,
            key
        )
        .fetch_all(&self.pool)
        .await?;
        let Some(first) = rows.first() else {
            return Ok(None);
        };
        if rows
            .iter()
            .any(|row| row.job != first.job || row.torrent != first.torrent)
        {
            return Err(sqlx::Error::Protocol("ambiguous download ownership".into()));
        }

        Ok(Some(DownloadScope {
            id: first.job.clone(),
            torrent: first.torrent,
            titles: rows.into_iter().map(|row| row.media).collect(),
        }))
    }

    // Read the date and replace the job in one statement. A concurrent metadata
    // correction either happens first or supersedes this revision afterwards.
    pub(crate) async fn defer_episode(&self, request: &str) -> sqlx::Result<bool> {
        let saved = sqlx::query!(
            "INSERT OR REPLACE INTO scheduled_jobs(kind,scope,scheduled_at,next_run)
             SELECT 'acquisition',a.acquisition_id,unixepoch(m.aired),unixepoch(m.aired)
             FROM acquisition_titles a JOIN title_metadata m USING(title_id)
             WHERE a.acquisition_id=? AND m.aired>date('now') LIMIT 1",
            request
        )
        .execute(&self.pool)
        .await?;
        if saved.rows_affected() == 0 {
            return Ok(false);
        }
        self.jobs_changed.notify_one();
        Ok(true)
    }

    pub(crate) async fn has_unaired(&self, request: &str) -> sqlx::Result<bool> {
        Ok(sqlx::query_scalar!(
            "SELECT a.title_id
            FROM acquisition_titles a JOIN title_metadata m USING(title_id)
            WHERE a.acquisition_id=? AND m.aired>date('now') LIMIT 1",
            request
        )
        .fetch_optional(&self.pool)
        .await?
        .is_some())
    }

    // A season archive is indivisible. Check current membership, including
    // episodes that were already requested when this job was created.
    pub(crate) async fn partial_season(&self, job: &str) -> sqlx::Result<bool> {
        sqlx::query_scalar!(
            r#"SELECT EXISTS(
                SELECT 1 FROM memberships sibling
                WHERE sibling.parent_id IN (
                    SELECT m.parent_id FROM acquisition_titles a
                    JOIN memberships m ON m.member_id=a.title_id
                    WHERE a.acquisition_id=?1
                ) AND NOT EXISTS (
                    SELECT 1 FROM acquisition_titles included
                    WHERE included.title_id=sibling.member_id AND included.acquisition_id=?1
                )
            ) AS "partial!: bool""#,
            job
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

pub(crate) struct Summary {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub requested_by: Option<String>,
    pub acquisition_id: Option<String>,
    pub download_id: Option<String>,
}

impl Database {
    pub(crate) async fn selection_page(
        &self,
        audience: &str,
        after: &str,
        limit: i64,
    ) -> sqlx::Result<Vec<Summary>> {
        sqlx::query_as!(Summary,
            r#"WITH selected(id,requested_by,acquisition_id) AS (
                SELECT title_id,requested_by,acquisition_id FROM acquisition_titles
                UNION ALL SELECT collection_id,requested_by,NULL FROM collection_selections
            )
            SELECT t.id,m.title,t.kind,s.requested_by AS "requested_by?",
                   s.acquisition_id AS "acquisition_id?",coalesce(j.id,n.job_id) AS "download_id?: String"
            FROM selected s JOIN titles t ON t.id=s.id JOIN title_metadata m ON m.title_id=t.id
            LEFT JOIN torrent_files f ON f.title_id=t.id
            LEFT JOIN torrent_jobs j ON j.hash=f.hash
            LEFT JOIN nzb_titles n ON n.title_id=t.id
            WHERE t.audience=? AND t.id>? ORDER BY t.id LIMIT ?"#,audience,after,limit)
            .fetch_all(&self.pool).await
    }
}
