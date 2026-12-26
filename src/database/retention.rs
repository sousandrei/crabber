mod playback;
use super::Database;
use crate::configuration::Retention;
pub(crate) use playback::Unit;
use sqlx::SqliteConnection;

impl Retention {
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::KeepEverything => "keep_everything",
            Self::Balanced => "balanced",
            Self::SaveSpace => "save_space",
        }
    }

    fn from_key(key: &str) -> Self {
        match key {
            "balanced" => Self::Balanced,
            "save_space" => Self::SaveSpace,
            _ => Self::KeepEverything,
        }
    }

    fn deadline(self, completed: i64, watched: Option<i64>) -> Option<i64> {
        let days = match (self, watched) {
            (Self::KeepEverything, _) => return None,
            (Self::Balanced, None) => 90,
            (Self::SaveSpace, None) => 30,
            (Self::Balanced, Some(_)) => 7,
            (Self::SaveSpace, Some(_)) => 1,
        };
        watched.unwrap_or(completed).checked_add(days * 86400)
    }
}

impl Database {
    pub(crate) async fn initialize_retention(&self, policy: Retention) -> sqlx::Result<()> {
        self.retention.get_or_init(|| policy);
        self.repair_retention().await
    }

    // Older verified downloads have no reliable completion timestamp. Start
    // their timer on first observation, never from a release or file date.
    pub(crate) async fn repair_retention(&self) -> sqlx::Result<()> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        sqlx::query!(
            "INSERT OR IGNORE INTO retention_units(title_id,torrent_id,nzb_id)
             SELECT f.title_id,t.id,NULL FROM torrent_files f
             JOIN torrent_jobs t USING(hash) JOIN acquisition_titles a USING(title_id)
             WHERE f.stamp IS NOT NULL AND t.stage='managed'
             UNION ALL
             SELECT n.title_id,NULL,n.job_id FROM nzb_titles n
             JOIN nzb_jobs j ON j.id=n.job_id JOIN acquisition_titles a USING(title_id)
             WHERE n.stamp IS NOT NULL AND j.state='Completed' AND j.removing=0"
        )
        .execute(&mut *tx)
        .await?;
        let ids = sqlx::query_scalar!("SELECT title_id FROM retention_units")
            .fetch_all(&mut *tx)
            .await?;
        for id in ids {
            self.recalculate(&mut tx, &id).await?;
            Self::queue_retention(&mut tx, &id).await?;
        }
        tx.commit().await?;
        self.jobs_changed.notify_one();
        Ok(())
    }

    pub(super) async fn record_completion(
        &self,
        tx: &mut SqliteConnection,
        title: &str,
        torrent: Option<&str>,
        nzb: Option<&str>,
    ) -> sqlx::Result<()> {
        let result = sqlx::query!(
            "INSERT OR IGNORE INTO retention_units(title_id,torrent_id,nzb_id)
             SELECT title_id,?,? FROM acquisition_titles WHERE title_id=?",
            torrent,
            nzb,
            title
        )
        .execute(&mut *tx)
        .await?;
        if result.rows_affected() > 0 {
            self.recalculate(tx, title).await?;
            Self::queue_retention(tx, title).await?;
        }
        Ok(())
    }

    async fn policy(&self, tx: &mut SqliteConnection, title: &str) -> sqlx::Result<Retention> {
        // At equal specificity prefer the longest protection.
        let key = sqlx::query_scalar!(
            "WITH RECURSIVE lineage(id,depth) AS (
                SELECT ?1,0 UNION ALL
                SELECT m.parent_id,l.depth+1 FROM lineage l
                JOIN memberships m ON m.member_id=l.id
                JOIN titles t ON t.id=m.parent_id
                WHERE l.depth<2 AND t.kind IN ('season','series')
             )
             SELECT p.policy FROM lineage l JOIN retention_overrides p ON p.title_id=l.id
             ORDER BY l.depth, CASE p.policy WHEN 'keep_everything' THEN 0 WHEN 'balanced' THEN 1 ELSE 2 END LIMIT 1",title
        ).fetch_optional(tx).await?;
        Ok(key.as_deref().map_or_else(
            || self.retention.get().copied().unwrap_or_default(),
            Retention::from_key,
        ))
    }

    async fn recalculate(&self, tx: &mut SqliteConnection, title: &str) -> sqlx::Result<()> {
        let row = sqlx::query!(
            "SELECT completed_at,watched_at FROM retention_units WHERE title_id=?",
            title
        )
        .fetch_one(&mut *tx)
        .await?;
        let deadline = self
            .policy(tx, title)
            .await?
            .deadline(row.completed_at, row.watched_at);
        sqlx::query!(
            "UPDATE retention_units SET expires_at=? WHERE title_id=? AND expires_at IS NOT ?",
            deadline,
            title,
            deadline
        )
        .execute(tx)
        .await?;
        Ok(())
    }

    pub(crate) async fn retention_override(&self, title: &str) -> sqlx::Result<Option<Retention>> {
        Ok(sqlx::query_scalar!(
            "SELECT policy FROM retention_overrides WHERE title_id=?",
            title
        )
        .fetch_optional(&self.pool)
        .await?
        .as_deref()
        .map(Retention::from_key))
    }

    pub(crate) async fn retention_status(
        &self,
        title: &str,
    ) -> sqlx::Result<(Retention, Option<i64>)> {
        let mut tx = self.pool.begin().await?;
        let policy = self.policy(&mut tx, title).await?;
        let expires = sqlx::query_scalar!(
            "SELECT expires_at FROM retention_units WHERE title_id=?",
            title
        )
        .fetch_optional(&mut *tx)
        .await?
        .flatten();
        tx.commit().await?;
        Ok((policy, expires))
    }

    pub(crate) async fn set_retention(
        &self,
        title: &str,
        policy: Option<Retention>,
    ) -> sqlx::Result<()> {
        let _guard = self.retention_changes.lock().await;
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        if let Some(policy) = policy {
            let key = policy.key();
            sqlx::query!(
                "INSERT OR REPLACE INTO retention_overrides(title_id,policy) VALUES (?,?)",
                title,
                key
            )
            .execute(&mut *tx)
            .await?;
        } else {
            sqlx::query!("DELETE FROM retention_overrides WHERE title_id=?", title)
                .execute(&mut *tx)
                .await?;
        }
        let affected = sqlx::query_scalar!(
            "SELECT title_id FROM retention_units WHERE title_id=?1
             OR title_id IN (SELECT member_id FROM memberships WHERE parent_id=?1)
             OR title_id IN (SELECT e.member_id FROM memberships s JOIN memberships e ON e.parent_id=s.member_id WHERE s.parent_id=?1)",title
        ).fetch_all(&mut *tx).await?;
        for id in affected {
            self.recalculate(&mut tx, &id).await?;
            Self::queue_retention(&mut tx, &id).await?;
        }
        tx.commit().await?;
        self.jobs_changed.notify_one();
        Ok(())
    }
}
