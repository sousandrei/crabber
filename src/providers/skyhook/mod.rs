//! General series discovery and TVDB official episode ordering.
mod normalize;
mod seasons;
#[cfg(test)]
mod tests;

use std::{num::NonZeroU32, sync::Arc};

use crabber_http::{Limits, Metrics};
use skyhook::{Client, Show};

use super::{ProviderResult, Source, store};
use crate::{
    CatalogError, Database,
    media::{InvalidId, Series, Title},
};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Provider(#[from] skyhook::Error),
    #[error(transparent)]
    Catalog(#[from] CatalogError),
    #[error(transparent)]
    Identifier(#[from] InvalidId),
    #[error("Skyhook series has no title")]
    MissingTitle,
    #[error("Skyhook returned conflicting official positions for one episode")]
    ConflictingEpisode,
}

#[derive(Clone)]
pub struct Skyhook {
    pub(crate) client: Client,
    database: Arc<Database>,
}

impl Skyhook {
    /// # Errors
    /// Fails if the HTTP transport cannot be initialized.
    pub fn new(database: Arc<Database>, limits: Limits, metrics: &Metrics) -> Result<Self, Error> {
        Ok(Self {
            client: Client::new(limits, metrics)?,
            database,
        })
    }

    /// Search only imports series summaries. Opening a result fetches episodes.
    ///
    /// # Errors
    /// Returns provider, identifier or catalog errors.
    pub async fn search(&self, term: &str) -> Result<Vec<ProviderResult<Title>>, Error> {
        store_search(&self.database, self.client.search(term).await?).await
    }

    pub(crate) async fn details_by_tmdb(
        &self,
        id: NonZeroU32,
    ) -> Result<Option<ProviderResult<Series>>, Error> {
        let shows = self.client.search(&format!("tmdb:{id}")).await?;
        let mut matches = shows.iter().filter(|show| show.tmdb_id == Some(id.get()));
        let (Some(show), None) = (matches.next(), matches.next()) else {
            return Ok(None);
        };

        let details = self.client.details(show.tvdb_id).await?;
        if details.tmdb_id != Some(id.get()) {
            return Ok(None);
        }
        store_details(&self.database, details).await
    }

    /// # Errors
    /// Fails if the request, hierarchy validation or catalog transaction fails.
    pub async fn details(&self, id: NonZeroU32) -> Result<Option<ProviderResult<Series>>, Error> {
        store_details(&self.database, self.client.details(id).await?).await
    }
}

async fn store_search(
    db: &Database,
    shows: Vec<Show>,
) -> Result<Vec<ProviderResult<Title>>, Error> {
    let mut results = Vec::with_capacity(shows.len());
    for show in shows {
        let title = match normalize::series_title(show) {
            Ok(Some(title)) => title,
            Ok(None) => continue,
            Err(Error::MissingTitle) => {
                tracing::warn!("skipping untitled Skyhook result");
                continue;
            }
            Err(error) => return Err(error),
        };

        if let Some(result) = store(db, title, Source::List).await? {
            results.push(result);
        }
    }
    Ok(results)
}

async fn store_details(
    db: &Database,
    mut show: Show,
) -> Result<Option<ProviderResult<Series>>, Error> {
    let id = show.tvdb_id;
    let groups = std::mem::take(&mut show.seasons);
    let episodes = std::mem::take(&mut show.episodes);
    let Some(title) = normalize::series_title(show)? else {
        return Ok(None);
    };

    let seasons = seasons::group(id, title.anime, groups, episodes)?;
    let series = Series {
        title: title.clone(),
        seasons,
    };
    Ok(Some(match db.import_series(series).await? {
        Some(stored) => ProviderResult::Stored(stored),
        None => ProviderResult::Ambiguous(Box::new(title)),
    }))
}
