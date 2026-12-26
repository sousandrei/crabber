use super::{Discovery, Error, request::audience};
use crate::{
    media::{CollectionId, Item, Title, TitleId, parse_uuid},
    providers::Mode,
};

#[derive(Debug)]
pub struct Member {
    pub position: Option<u32>,
    pub title: Title,
}

impl Discovery {
    pub(crate) fn authorize_cleanup(&self, mode: Mode) -> Result<(), Error> {
        self.cache.authorize(mode)
    }

    /// Resolve a public UUID without asking clients to guess the kind of title.
    ///
    /// # Errors
    /// Rejects invalid IDs, disabled modes and inaccessible records.
    pub async fn lookup(&self, id: &str, mode: Mode) -> Result<Item, Error> {
        self.cache.authorize(mode)?;
        let key = parse_uuid(id).map_err(|_| Error::InvalidId)?;
        self.cache
            .db
            .catalog_item(key, audience(mode))
            .await?
            .ok_or(Error::Unavailable)
    }

    /// Read immediate members in catalog order, scoped to the current audience.
    ///
    /// # Errors
    /// Fails for inaccessible parents, disabled modes and catalog failures.
    pub async fn members(&self, parent: CollectionId, mode: Mode) -> Result<Vec<Member>, Error> {
        self.cache.authorize(mode)?;
        let db = &self.cache.db;
        let expected = audience(mode);
        if !db
            .title(TitleId::Collection(parent))
            .await?
            .is_some_and(|t| t.audience == expected)
        {
            return Err(Error::Unavailable);
        }

        let links = db.members(parent).await?;
        let ids = links.iter().map(|link| link.member).collect();
        let mut titles = db.discovery_titles(&ids).await?;
        self.cache.authorize(mode)?;

        Ok(links
            .into_iter()
            .filter_map(|link| {
                let title = titles
                    .remove(&link.member)
                    .filter(|t| t.audience == expected)?;
                Some(Member {
                    position: link.position,
                    title,
                })
            })
            .collect())
    }
}
