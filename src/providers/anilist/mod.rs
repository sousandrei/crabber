//! Anime search and details. One transport budget covers both browsing modes.
mod normalize;
#[cfg(test)]
mod tests;

use std::{
    num::NonZeroU32,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use anilist::{Anime, Client};
use crabber_http::{Limits, Metrics};

use super::ProviderResult;
use crate::{
    CatalogError, Database,
    media::{InvalidId, Resolution, Title},
};

pub use super::Mode;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Provider(#[from] anilist::Error),
    #[error(transparent)]
    Catalog(#[from] CatalogError),
    #[error(transparent)]
    Identifier(#[from] InvalidId),
    #[error("adult browsing is disabled")]
    AdultDisabled,
}

pub struct AniList {
    pub(crate) client: Client,
    database: Arc<Database>,
    pub(crate) adult_enabled: Arc<AtomicBool>,
}

impl AniList {
    /// # Errors
    /// Fails if the HTTP transport cannot be initialized.
    pub fn new(database: Arc<Database>, limits: Limits, metrics: &Metrics) -> Result<Self, Error> {
        Ok(Self {
            client: Client::new(limits, metrics)?,
            database,
            adult_enabled: Arc::default(),
        })
    }

    /// Apply the administrator's global setting independently of the requested mode.
    pub fn set_adult_enabled(&mut self, enabled: bool) {
        self.adult_enabled.store(enabled, Ordering::Relaxed);
    }

    fn adult_filter(&self, mode: Mode) -> Result<bool, Error> {
        match mode {
            Mode::General => Ok(false),
            Mode::Adult if self.adult_enabled.load(Ordering::Relaxed) => Ok(true),
            Mode::Adult => Err(Error::AdultDisabled),
        }
    }

    /// # Errors
    /// Fails for disabled adult browsing, provider errors or catalog errors.
    pub async fn search(
        &self,
        term: &str,
        mode: Mode,
    ) -> Result<Vec<ProviderResult<Title>>, Error> {
        let adult = self.adult_filter(mode)?;
        let anime = self.client.search(term, adult).await?;
        self.import_list(anime, mode).await
    }

    pub(crate) async fn adult_feed(
        &self,
        upcoming: bool,
    ) -> Result<Vec<ProviderResult<Title>>, Error> {
        self.adult_filter(Mode::Adult)?;
        let anime = self.client.adult_feed(upcoming).await?;
        self.import_list(anime, Mode::Adult).await
    }

    async fn import_list(
        &self,
        anime: Vec<Anime>,
        mode: Mode,
    ) -> Result<Vec<ProviderResult<Title>>, Error> {
        let mut results = Vec::with_capacity(anime.len());

        for entry in anime {
            if let Some(result) = store(&self.database, entry, mode).await? {
                results.push(result);
            }
        }
        Ok(results)
    }

    /// # Errors
    /// Fails for disabled adult browsing, provider errors or catalog errors.
    pub async fn details(
        &self,
        id: NonZeroU32,
        mode: Mode,
    ) -> Result<Option<ProviderResult<Title>>, Error> {
        let adult = self.adult_filter(mode)?;
        let Some(entry) = self.client.details(id, adult).await? else {
            return Ok(None);
        };
        store(&self.database, entry, mode).await
    }
}

async fn store(
    db: &Database,
    anime: Anime,
    mode: Mode,
) -> Result<Option<ProviderResult<Title>>, Error> {
    let Some(title) = normalize::title(anime, mode)? else {
        return Ok(None);
    };

    let result = match db.import_anime(&title).await? {
        Resolution::Created(_) => ProviderResult::Stored(title),
        Resolution::Matched(id) => {
            let stored = db.title(id).await?.ok_or(CatalogError::MissingTitle)?;
            ProviderResult::Stored(stored)
        }
        Resolution::Ambiguous => ProviderResult::Ambiguous(Box::new(title)),
    };
    Ok(Some(result))
}
