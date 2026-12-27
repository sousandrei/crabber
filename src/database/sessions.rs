use super::Database;

impl Database {
    pub(crate) async fn save_session(
        &self,
        digest: &[u8],
        encrypted: &[u8],
        expires: i64,
    ) -> sqlx::Result<()> {
        let mut tx = self.pool.begin().await?;
        sqlx::query!("DELETE FROM access_session WHERE expires_at <= unixepoch()")
            .execute(&mut *tx)
            .await?;
        sqlx::query!(
            "INSERT INTO access_session (digest, encrypted_identity, expires_at) VALUES (?, ?, ?)",
            digest,
            encrypted,
            expires
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await
    }

    pub(crate) async fn load_session(&self, digest: &[u8]) -> sqlx::Result<Option<(Vec<u8>, i64)>> {
        let row = sqlx::query!("SELECT encrypted_identity, expires_at FROM access_session WHERE digest = ? AND expires_at > unixepoch()",digest)
            .fetch_optional(&self.pool).await?;
        Ok(row.map(|row| (row.encrypted_identity, row.expires_at)))
    }

    pub(crate) async fn extend_session(&self, digest: &[u8], expires: i64) -> sqlx::Result<()> {
        sqlx::query!("UPDATE access_session SET expires_at = ? WHERE digest = ? AND expires_at > unixepoch() AND expires_at < ?", expires, digest, expires)
            .execute(&self.pool).await?;
        Ok(())
    }

    pub(crate) async fn revoke_session(&self, digest: &[u8]) -> sqlx::Result<()> {
        sqlx::query!("DELETE FROM access_session WHERE digest = ?", digest)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn revoked_and_expired_sessions_cannot_be_renewed() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("db");
        let db = Database::open(&path).await?;
        let later = time::OffsetDateTime::now_utc().unix_timestamp() + 3600;
        db.save_session(b"active", b"data", later).await?;
        db.save_session(b"expired", b"data", 0).await?;
        db.close().await;

        let db = Database::open(&path).await?;
        db.extend_session(b"active", later + 3600).await?;
        assert_eq!(db.load_session(b"active").await?.unwrap().1, later + 3600);
        db.revoke_session(b"active").await?;
        for key in [b"active".as_slice(), b"expired"] {
            db.extend_session(key, later + 7200).await?;
            assert!(db.load_session(key).await?.is_none());
        }
        Ok(())
    }
}
