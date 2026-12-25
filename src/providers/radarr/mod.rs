//! General movie discovery. Search and trending share catalog identities with details.
mod normalize;
#[cfg(test)]
mod tests;

use std::{num::NonZeroU32, sync::Arc};

use crabber_http::{Limits, Metrics};
use radarr::{Client, Movie};

use self::normalize::normalize;
use crate::{
    CatalogError, Database,
    media::{Audience, InvalidId, Resolution, Title},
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

#[derive(Debug)]
pub enum MovieResult {
    Stored(Title),
    /// Display separately. Its provisional ID does not refer to a stored title.
    Ambiguous(Title),
}

#[derive(Clone)]
pub struct Radarr {
    client: Client,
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
        store(&self.database, title, Source::Details).await
    }
}

enum Source {
    List,
    Details,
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

async fn store(db: &Database, title: Title, source: Source) -> Result<Option<MovieResult>, Error> {
    if title.audience != Audience::General {
        return Ok(None);
    }

    let result = match db.resolve_or_insert(&title).await? {
        Resolution::Created(_) => MovieResult::Stored(title),
        Resolution::Ambiguous => MovieResult::Ambiguous(title),
        Resolution::Matched(id) => {
            let mut stored = db.title(id).await?.ok_or(CatalogError::MissingTitle)?;
            // Sparse lists must not replace previously fetched details.
            if matches!(source, Source::Details) || stored.metadata.title.is_empty() {
                db.update_metadata(id, &title.metadata).await?;
                stored.metadata = title.metadata;
            }
            MovieResult::Stored(stored)
        }
    };
    Ok(Some(result))
}
