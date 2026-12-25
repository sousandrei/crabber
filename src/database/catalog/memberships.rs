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
