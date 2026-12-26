use sqlx::SqliteConnection;

use super::{CatalogError, Database, Result, memberships, metadata, read_ids, resolution};
use crate::media::{
    CollectionKind, Item, MediaKind, Membership, Resolution, Series, Title, TitleId,
};

impl Database {
    /// Resolve the entire hierarchy under one lock. A conflict at any depth
    /// leaves the existing catalog unchanged.
    ///
    /// # Errors
    /// Fails for unsupported relationships, malformed data or database errors.
    pub async fn import_series(&self, mut series: Series) -> Result<Option<Series>> {
        if !matches!(
            series.title.item,
            Item::Collection(_, CollectionKind::Series)
        ) {
            return Err(CatalogError::InvalidTitle);
        }

        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        let Some(show) = refresh(&mut tx, &mut series.title).await? else {
            return Ok(None);
        };

        for (&number, season) in &mut series.seasons {
            if !matches!(
                season.title.item,
                Item::Collection(_, CollectionKind::Season | CollectionKind::Specials)
            ) {
                return Err(CatalogError::InvalidTitle);
            }
            let Some(group) = refresh(&mut tx, &mut season.title).await? else {
                return Ok(None);
            };
            let link = Membership::new(show, group, Some(number))?;
            memberships::write(&mut tx, link).await?;

            for (position, episode) in &mut season.episodes {
                if !matches!(
                    episode.item,
                    Item::Media(_, MediaKind::Episode | MediaKind::Special)
                ) {
                    return Err(CatalogError::InvalidTitle);
                }
                let Some(item) = refresh(&mut tx, episode).await? else {
                    return Ok(None);
                };
                let link = Membership::new(group, item, Some(*position))?;
                memberships::write(&mut tx, link).await?;
            }
        }

        tx.commit().await?;
        self.jobs_changed.notify_one();
        Ok(Some(series))
    }
}

async fn refresh(db: &mut SqliteConnection, title: &mut Title) -> Result<Option<Item>> {
    match resolution::resolve_title(db, title).await? {
        Resolution::Created(_) => {}
        Resolution::Ambiguous => return Ok(None),
        Resolution::Matched(id) => {
            title.item = match (title.item, id) {
                (Item::Collection(_, kind), TitleId::Collection(key)) => {
                    Item::Collection(key, kind)
                }
                (Item::Media(_, kind), TitleId::Media(key)) => Item::Media(key, kind),
                _ => return Err(CatalogError::InvalidTitle),
            };

            let key = id.to_string();
            if matches!(title.item, Item::Collection(_, CollectionKind::Series))
                && super::anime::primary(db, &key).await?.is_some()
            {
                title.anime = true;
                if let Some(mut preferred) = metadata::read(db, &key).await? {
                    preferred.fill_missing(std::mem::take(&mut title.metadata));
                    title.metadata = preferred;
                }
            }
            metadata::write(db, &key, &title.metadata).await?;
            title.external_ids = read_ids(db, &key).await?;
        }
    }

    Ok(Some(title.item))
}
