use super::Database;

pub(crate) struct FileSize {
    pub id: String,
    pub job: String,
    pub torrent: bool,
    pub bytes: Option<i64>,
    pub stamp: Option<String>,
}

// Reuse the same verified file lengths for cleanup and interactive previews.
pub(crate) fn estimated_bytes(bytes: Option<i64>, stamp: Option<&str>) -> Option<u64> {
    if let Some(bytes) = bytes {
        return u64::try_from(bytes).ok();
    }
    let (_, file) = stamp?.split_once('|')?;
    let (_, size, _): (serde::de::IgnoredAny, u64, serde::de::IgnoredAny) =
        serde_json::from_str(file).ok()?;
    Some(size)
}

impl Database {
    pub(crate) async fn reserved_bytes(&self) -> sqlx::Result<i64> {
        sqlx::query_scalar!(r#"SELECT coalesce(sum(reserved),0) AS "reserved!: i64"
        FROM acquisitions WHERE EXISTS(SELECT 1 FROM acquisition_titles WHERE acquisition_id=acquisitions.id)"#)
        .fetch_one(&self.pool).await
    }

    pub(crate) async fn media_sizes(&self, ids: &str) -> sqlx::Result<Vec<FileSize>> {
        sqlx::query_as!(
            FileSize,
            r#"SELECT r.title_id AS "id!",coalesce(r.torrent_id,r.nzb_id) AS "job!: String",
          r.torrent_id IS NOT NULL AS "torrent!: bool",f.bytes AS "bytes?",n.stamp AS "stamp?"
          FROM retention_units r JOIN titles t ON t.id=r.title_id AND t.audience='general'
          LEFT JOIN torrent_jobs j ON j.id=r.torrent_id
          LEFT JOIN torrent_files f ON f.hash=j.hash AND f.title_id=r.title_id
          LEFT JOIN nzb_titles n ON n.job_id=r.nzb_id AND n.title_id=r.title_id
          WHERE r.title_id IN (SELECT value FROM json_each(?))"#,
            ids
        )
        .fetch_all(&self.pool)
        .await
    }
}
