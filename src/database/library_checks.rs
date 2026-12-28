use super::Database;

impl Database {
    pub(crate) async fn retry_library_update(
        &self,
        id: crate::media::MediaId,
    ) -> anyhow::Result<bool> {
        let Some(path) = self
            .published_path(crate::media::TitleId::Media(id))
            .await?
        else {
            return Ok(false);
        };
        // Use the same eligibility rule as Activity, scoped to this one title.
        let rows = self.activity_for(Some(&id.to_string()), None).await?;
        if !rows.iter().any(|row| row.jellyfin_delayed) {
            return Ok(false);
        }

        let scope = serde_json::to_string(&(id, path, jellyfin::Update::Created))?;
        self.schedule_job(
            "jellyfin",
            &scope,
            time::OffsetDateTime::now_utc().unix_timestamp(),
            None,
            false,
        )
        .await?;
        self.jobs_changed.notify_one();
        Ok(true)
    }

    // Keep the original deadline across restarts. A fresh revision prevents the
    // scheduler from deleting the successor when the current check completes.
    pub(crate) async fn start_library_check(&self, key: &str) -> sqlx::Result<()> {
        sqlx::query!(
            "INSERT OR REPLACE INTO scheduled_jobs(kind,scope,scheduled_at,next_run)
             VALUES ('jellyfin_check',?,unixepoch(),unixepoch()+10)",
            key
        )
        .execute(&self.pool)
        .await?;
        self.jobs_changed.notify_one();
        Ok(())
    }

    pub(crate) async fn library_check(&self, key: &str) -> sqlx::Result<Option<(i64, i64)>> {
        Ok(sqlx::query!(
            r#"SELECT revision AS "revision!", unixepoch()-scheduled_at AS "age!: i64"
               FROM scheduled_jobs WHERE kind='jellyfin_check' AND scope=?"#,
            key
        )
        .fetch_optional(&self.pool)
        .await?
        .map(|row| (row.revision, row.age)))
    }

    pub(crate) async fn advance_library_check(
        &self,
        revision: i64,
        offset: i64,
    ) -> sqlx::Result<()> {
        sqlx::query!(
            "INSERT OR REPLACE INTO scheduled_jobs(kind,scope,scheduled_at,next_run)
             SELECT kind,scope,scheduled_at,scheduled_at+? FROM scheduled_jobs WHERE revision=?",
            offset,
            revision
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
