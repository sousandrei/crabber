use super::Title;
use crate::{Database, acquisition::Request};
use sqlx::{Error, SqliteConnection};

#[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug)]
pub(crate) struct Swap {
    acquisition: String,
    originals: Vec<Original>,
}

#[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug)]
struct Original {
    title: String,
    number: u32,
    acquisition: String,
    job: String,
    hash: Option<String>,
}

impl Database {
    pub(crate) async fn season_swap(&self, id: &str) -> sqlx::Result<Option<Swap>> {
        let mut conn = self.pool.acquire().await?;
        plan(&mut conn, id).await
    }
}

// Only replace complete, individually managed files. A missing sibling,
// stale selection or shared transfer makes the entire swap ineligible.
async fn plan(conn: &mut SqliteConnection, id: &str) -> sqlx::Result<Option<Swap>> {
    let rows = sqlx::query!(
        r#"SELECT m.member_id AS title,m.position AS number,
 a.acquisition_id AS "owner?",r.nzb_id,r.torrent_id,t.hash AS "hash?"
 FROM memberships m
 LEFT JOIN acquisition_titles a ON a.title_id=m.member_id
 LEFT JOIN retention_units r ON r.title_id=m.member_id
 LEFT JOIN torrent_jobs t ON t.id=r.torrent_id
 WHERE m.parent_id IN (
 SELECT parent_id FROM memberships JOIN acquisition_titles ON member_id=title_id
 WHERE acquisition_id=?1)
 AND (a.acquisition_id IS NULL OR a.acquisition_id<>?1)
 ORDER BY m.member_id"#,
        id
    )
    .fetch_all(&mut *conn)
    .await?;
    if rows.is_empty() {
        return Ok(None);
    }
    let mut originals = Vec::new();
    for row in rows {
        let (Some(owner), Some(number), Some(job)) =
            (row.owner, row.number, row.nzb_id.or(row.torrent_id))
        else {
            return Ok(None);
        };
        let eligible = sqlx::query_scalar!(
            r#"SELECT (
 (SELECT COUNT(*) FROM acquisition_titles WHERE acquisition_id=?1)=1 AND (
 EXISTS(SELECT 1 FROM nzb_jobs n JOIN nzb_titles f ON f.job_id=n.id
 WHERE n.id=?2 AND f.title_id=?3 AND n.removing=0 AND n.state='Completed' AND f.stamp IS NOT NULL
 AND (SELECT COUNT(*) FROM nzb_titles WHERE job_id=n.id)=1)
 OR EXISTS(SELECT 1 FROM torrent_jobs t JOIN torrent_files f USING(hash)
 WHERE t.id=?2 AND f.title_id=?3 AND f.stamp IS NOT NULL AND t.stage='managed'
 AND NOT EXISTS(SELECT 1 FROM torrent_removals WHERE job_id=t.id)
 AND (SELECT COUNT(title_id) FROM torrent_files WHERE hash=t.hash)=1)
 )) AS "eligible!: bool""#,
            owner,
            job,
            row.title
        )
        .fetch_one(&mut *conn)
        .await?;
        if !eligible {
            return Ok(None);
        }
        originals.push(Original {
            title: row.title,
            number: u32::try_from(number).map_err(|e| Error::Decode(e.into()))?,
            acquisition: owner,
            job,
            hash: row.hash,
        });
    }
    Ok(Some(Swap {
        acquisition: id.to_owned(),
        originals,
    }))
}

impl Swap {
    pub(super) fn extend(&self, titles: &mut Vec<Title>) -> sqlx::Result<()> {
        let season = titles
            .first()
            .and_then(|t| t.season)
            .ok_or(Error::RowNotFound)?;
        for row in &self.originals {
            titles.push(Title {
                id: row.title.parse().map_err(|_| Error::RowNotFound)?,
                season: Some(season),
                episode: Some(row.number),
                output: None,
                stamp: None,
            });
        }
        Ok(())
    }

    pub(super) async fn promote(
        &self,
        conn: &mut SqliteConnection,
        id: &str,
        outputs: &[Title],
    ) -> sqlx::Result<()> {
        let key = &self.acquisition;
        if plan(conn, key).await?.as_ref() != Some(self) {
            return Err(Error::RowNotFound);
        }
        let spec = sqlx::query_scalar!("SELECT request FROM acquisitions WHERE id=?", key)
            .fetch_one(&mut *conn)
            .await?;
        let mut request: Request =
            serde_json::from_str(&spec).map_err(|e| Error::Decode(e.into()))?;
        self.verify_outputs(&request, outputs)?;
        for old in &self.originals {
            old.retire(conn, id).await?;
            request.titles.push((
                old.title.parse().map_err(|_| Error::RowNotFound)?,
                Some(old.number),
            ));
            sqlx::query!(
                "UPDATE acquisition_titles SET acquisition_id=? WHERE title_id=?",
                key,
                old.title
            )
            .execute(&mut *conn)
            .await?;
            sqlx::query!(
                "UPDATE retention_units SET torrent_id=NULL,nzb_id=? WHERE title_id=?",
                id,
                old.title
            )
            .execute(&mut *conn)
            .await?;
        }
        request.titles.sort_by_key(|t| t.1);
        request.query.episode = None;
        let updated = serde_json::to_string(&request).map_err(|e| Error::Decode(e.into()))?;
        sqlx::query!("UPDATE acquisitions SET request=? WHERE id=?", updated, key)
            .execute(&mut *conn)
            .await?;
        sqlx::query!("UPDATE nzb_jobs SET pack_plan=NULL WHERE id=?", id)
            .execute(conn)
            .await?;
        Ok(())
    }

    fn verify_outputs(&self, req: &Request, outputs: &[Title]) -> sqlx::Result<()> {
        let mut expected = req
            .titles
            .iter()
            .map(|(id, n)| (id.to_string(), *n))
            .collect::<std::collections::BTreeMap<_, _>>();
        for row in &self.originals {
            expected.insert(row.title.clone(), Some(row.number));
        }
        for t in outputs {
            if t.output.is_none()
                || t.stamp.is_none()
                || t.season != req.query.season
                || expected.remove(&t.id.to_string()) != Some(t.episode)
            {
                return Err(Error::RowNotFound);
            }
        }
        if !expected.is_empty() {
            return Err(Error::RowNotFound);
        }
        Ok(())
    }
}

impl Original {
    async fn retire(&self, conn: &mut SqliteConnection, pack: &str) -> sqlx::Result<()> {
        let (kind, scope) = if let Some(hash) = &self.hash {
            sqlx::query!("INSERT INTO torrent_removals(job_id) VALUES (?)", self.job)
                .execute(&mut *conn)
                .await?;
            ("torrent_ownership", hash)
        } else {
            sqlx::query!("UPDATE nzb_jobs SET removing=1,retired_title=(SELECT json_object('id',title_id,'season',season,'episode',episode,'output',output,'stamp',stamp) FROM nzb_titles WHERE job_id=?1) WHERE id=?1",self.job).execute(&mut *conn).await?;
            sqlx::query!("DELETE FROM nzb_titles WHERE job_id=?", self.job)
                .execute(&mut *conn)
                .await?;
            ("sabnzbd", &self.job)
        };
        sqlx::query!(
            "INSERT INTO nzb_titles(job_id,title_id,season,episode)
 SELECT ?,?,season,? FROM nzb_titles WHERE job_id=? LIMIT 1",
            pack,
            self.title,
            self.number,
            pack
        )
        .execute(&mut *conn)
        .await?;
        sqlx::query!("INSERT OR REPLACE INTO scheduled_jobs(kind,scope,scheduled_at,next_run) VALUES (?,?,unixepoch(),unixepoch())",kind,scope).execute(conn).await?;
        Ok(())
    }
}
