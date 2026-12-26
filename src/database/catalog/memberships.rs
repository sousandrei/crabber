use super::{Database, Result, lookup_item, types};
use crate::media::{CollectionId, Membership, TitleId};

impl Database {
    /// Add a member or change its position within this collection only.
    ///
    /// # Errors
    /// Fails for missing titles, invalid relationships or database errors.
    pub async fn set_membership(&self, membership: Membership) -> Result<()> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let parent = lookup_item(&mut tx, TitleId::Collection(membership.parent)).await?;
        let child = lookup_item(&mut tx, membership.member).await?;
        Membership::new(parent, child, membership.position)?;

        write(&mut tx, membership).await?;
        tx.commit().await?;
        self.jobs_changed.notify_one();
        Ok(())
    }

    /// Return immediate members in order, followed by those without a position.
    ///
    /// # Errors
    /// Fails for invalid stored values or database errors.
    pub async fn members(&self, parent: CollectionId) -> Result<Vec<Membership>> {
        let key = parent.to_string();
        let rows = sqlx::query!(
            "SELECT m.member_id, m.position, t.kind
             FROM memberships m JOIN titles t ON t.id = m.member_id
             WHERE m.parent_id = ?
             ORDER BY m.position NULLS LAST, m.member_id",
            key
        )
        .fetch_all(&self.pool)
        .await?;

        rows.into_iter()
            .map(|row| {
                Ok(Membership {
                    parent,
                    member: types::item(&row.member_id, &row.kind)?.id(),
                    position: row.position.map(u32::try_from).transpose()?,
                })
            })
            .collect()
    }
}

pub(super) async fn write(db: &mut sqlx::SqliteConnection, membership: Membership) -> Result<()> {
    let parent_id = membership.parent.to_string();
    let member_id = membership.member.to_string();
    let position = membership.position.map(i64::from);

    // Memberships outlive selection and cache expiry. A refresh or renumbering
    // must never turn a previously removed episode into a new one.
    if matches!(membership.member, TitleId::Media(_)) {
        sqlx::query!(
            "INSERT OR IGNORE INTO scheduled_jobs(kind,scope,scheduled_at,next_run)
            SELECT 'episode_added',?1,unixepoch(),unixepoch()
            FROM memberships s JOIN collection_selections c ON c.series_id=s.parent_id
            JOIN titles t ON t.id=?1 JOIN titles root ON root.id=c.series_id
            WHERE s.member_id=?2 AND c.collection_id IN (s.parent_id,s.member_id)
              AND t.audience=root.audience AND t.kind IN ('episode','special')
              AND NOT EXISTS (SELECT 1 FROM memberships WHERE member_id=?1)
              AND NOT EXISTS (SELECT 1 FROM wanted_media WHERE title_id=?1)
            LIMIT 1",
            member_id,
            parent_id
        )
        .execute(&mut *db)
        .await?;
    }
    sqlx::query!(
        "INSERT INTO memberships (parent_id, member_id, position) VALUES (?, ?, ?)
             ON CONFLICT(parent_id, member_id) DO UPDATE SET position = excluded.position",
        parent_id,
        member_id,
        position
    )
    .execute(db)
    .await?;
    Ok(())
}
