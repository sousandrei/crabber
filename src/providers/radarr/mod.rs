//! General movie discovery. Search and trending share catalog identities with details.
mod normalize;
#[cfg(test)]
mod tests;

use std::{num::NonZeroU32, sync::Arc};

use crabber_http::{Limits, Metrics};
use radarr::{Client, Movie};

use self::normalize::normalize;
use super::{Source, store};
use crate::{
    CatalogError, Database,
    media::{InvalidId, Title},
};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Provider(#[from] radarr::Error),
    #[error(transparent)]
    Catalog(#[from] CatalogError),
    #[error(transparent)]
    Identifier(#[from] InvalidId),
    #[error("Radarr movie has no title")]
    MissingTitle,
}

pub type MovieResult = super::ProviderResult<Title>;

#[derive(Clone)]
pub struct Radarr {
    pub(crate) client: Client,
    database: Arc<Database>,
}

impl Radarr {
    /// # Errors
    /// Fails if the shared HTTP client cannot be initialized.
    pub fn new(database: Arc<Database>, limits: Limits, metrics: &Metrics) -> Result<Self, Error> {
        Ok(Self {
            client: Client::new(limits, metrics)?,
            database,
        })
    }

    /// # Errors
    /// Returns provider or catalog errors.
    pub async fn search(&self, query: &str, year: Option<u16>) -> Result<Vec<MovieResult>, Error> {
        store_list(&self.database, self.client.search(query, year).await?).await
    }

    /// # Errors
    /// Returns provider or catalog errors.
    pub async fn trending(&self) -> Result<Vec<MovieResult>, Error> {
        store_list(&self.database, self.client.trending().await?).await
    }

    /// Only titles classified for the general catalog are returned.
    ///
    /// # Errors
    /// Fails if the provider, normalization or catalog operation fails.
    pub async fn details(&self, id: NonZeroU32) -> Result<Option<MovieResult>, Error> {
        let title = normalize(self.client.movie(id).await?)?;
        Ok(store(&self.database, title, Source::Details).await?)
    }
}

async fn store_list(db: &Database, movies: Vec<Movie>) -> Result<Vec<MovieResult>, Error> {
    let mut results = Vec::with_capacity(movies.len());
    for movie in movies {
        let title = match normalize(movie) {
            Ok(title) => title,
            Err(Error::MissingTitle) => {
                tracing::warn!("skipping untitled Radarr result");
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
