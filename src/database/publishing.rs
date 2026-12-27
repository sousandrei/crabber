use super::Database;
use crate::media::{MediaId, TitleId};

pub(crate) struct Source {
    pub folder: Option<String>,
    pub file: String,
    pub stamp: String,
    pub bytes: Option<i64>,
}

pub(crate) struct Link {
    pub relative_path: String,
    pub identity: String,
    pub source_stamp: String,
}

impl Database {
    pub(crate) async fn unpublished(&self) -> sqlx::Result<Vec<String>> {
        sqlx::query_scalar!(
            r#"SELECT title_id as "id!" FROM (
           SELECT title_id FROM nzb_titles WHERE stamp IS NOT NULL
           UNION SELECT title_id FROM torrent_files WHERE stamp IS NOT NULL AND title_id IS NOT NULL
        ) EXCEPT SELECT title_id FROM library_links"#
        )
        .fetch_all(&self.pool)
        .await
    }

    pub(crate) async fn source_file(&self, id: MediaId) -> sqlx::Result<Option<Source>> {
        let key = id.to_string();
        let mut files = sqlx::query_as!(
            Source,
            r#"SELECT NULL AS "folder?: String", output AS "file!",stamp AS "stamp!",NULL AS "bytes?: i64"
            FROM nzb_titles WHERE title_id=?1 AND stamp IS NOT NULL
            UNION ALL SELECT j.completed, f.path, f.stamp, f.bytes
            FROM torrent_files f JOIN torrent_jobs j USING(hash) WHERE title_id=?1 AND stamp IS NOT NULL"#,
            key
        )
        .fetch_all(&self.pool)
        .await?;

        if files.len() > 1 {
            return Err(sqlx::Error::Protocol("ambiguous library source".into()));
        }
        Ok(files.pop())
    }

    pub(crate) async fn link(&self, id: MediaId) -> sqlx::Result<Option<Link>> {
        let key = id.to_string();
        sqlx::query_as!(
            Link,
            "SELECT relative_path,identity,source_stamp FROM library_links WHERE title_id=?",
            key
        )
        .fetch_optional(&self.pool)
        .await
    }

    pub(crate) async fn published_path(&self, title: TitleId) -> sqlx::Result<Option<String>> {
        let Some(root) = &self.media_root else {
            return Ok(None);
        };
        let Some(lib) = self.library.get() else {
            return Ok(None);
        };
        let key = title.to_string();
        let path = match title {
            TitleId::Media(id) => self.link(id).await?.map(|l| l.relative_path),
            TitleId::Collection(_) => sqlx::query_scalar!(
                "SELECT l.relative_path FROM library_links l
                JOIN memberships e ON e.member_id=l.title_id JOIN memberships s ON s.member_id=e.parent_id
                WHERE s.parent_id=? ORDER BY s.position,e.position LIMIT 1",
                key
            )
            .fetch_optional(&self.pool)
            .await?
            .map(|p| p.split('/').take(2).collect::<Vec<_>>().join("/")),
        };
        Ok(path.and_then(|p| lib.map(&root.join("library").join(p))))
    }

    // Link bookkeeping and Jellyfin notifications must survive a restart together.
    pub(crate) async fn record_link(
        &self,
        id: MediaId,
        path: &str,
        link: Option<&Link>,
    ) -> sqlx::Result<()> {
        let key = id.to_string();
        let mut tx = self.pool.begin().await?;
        let change = if let Some(row) = link {
            sqlx::query!(
                "INSERT INTO library_links(title_id,relative_path,identity,source_stamp) VALUES(?,?,?,?)",
                key,
                row.relative_path,
                row.identity,
                row.source_stamp
            )
            .execute(&mut *tx)
            .await?;
            jellyfin::Update::Created
        } else {
            sqlx::query!("DELETE FROM library_links WHERE title_id=?", key)
                .execute(&mut *tx)
                .await?;
            jellyfin::Update::Deleted
        };
        sqlx::query!("DELETE FROM jellyfin_items WHERE title_id=?", key)
            .execute(&mut *tx)
            .await?;
        let scope = serde_json::to_string(&(id, path, change))
            .map_err(|e| sqlx::Error::Protocol(e.to_string()))?;
        sqlx::query!(
            "INSERT OR REPLACE INTO scheduled_jobs(kind,scope,scheduled_at,next_run)
            VALUES ('jellyfin',?,unixepoch(),unixepoch())",
            scope
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        self.jobs_changed.notify_one();
        Ok(())
    }
}
