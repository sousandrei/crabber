//! Client for the hosted Radarr Metadata service. No local Radarr instance is required.
pub mod extras;
mod movie;
#[cfg(test)]
mod tests;

use std::num::NonZeroU32;

use crabber_http::{Limits, Metrics};
use serde::Serialize;

pub use movie::{Image, Movie, Rating};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Http(#[from] crabber_http::Error),
    #[error("Radarr returned a different TMDB movie than requested")]
    MismatchedMovie,
}

#[derive(Clone)]
pub struct Client(crabber_http::Client);

#[derive(Serialize)]
struct Search<'a> {
    q: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    year: Option<u16>,
}

impl Client {
    /// Share one client across movie searches, lookups and feeds.
    ///
    /// # Errors
    /// Returns an error if the transport cannot be initialized.
    pub fn new(limits: Limits, metrics: &Metrics) -> Result<Self, Error> {
        Self::at("https://api.radarr.video/v1/", limits, metrics)
    }

    fn at(base: &str, limits: Limits, metrics: &Metrics) -> Result<Self, Error> {
        Ok(Self(crabber_http::Client::new(
            "radarr", base, limits, metrics,
        )?))
    }

    /// Search by title, optionally narrowing by year. Preserve provider ordering.
    ///
    /// # Errors
    /// Returns transport, status and response decoding errors.
    pub async fn search(&self, query: &str, year: Option<u16>) -> Result<Vec<Movie>, Error> {
        let q = query.trim();
        if q.is_empty() {
            return Ok(Vec::new());
        }

        Ok(self.0.get_json("search", &Search { q, year }).await?)
    }

    /// Fetch details by TMDB movie ID.
    ///
    /// # Errors
    /// Fails for a mismatched identity, HTTP failure or invalid response.
    pub async fn movie(&self, id: NonZeroU32) -> Result<Movie, Error> {
        let movie: Movie = self.0.get_json(&format!("movie/{id}"), &()).await?;
        if movie.tmdb_id != id {
            return Err(Error::MismatchedMovie);
        }
        Ok(movie)
    }

    /// Fetch the hosted trending movie feed.
    ///
    /// # Errors
    /// Returns transport, status and response decoding errors.
    pub async fn trending(&self) -> Result<Vec<Movie>, Error> {
        Ok(self.0.get_json("list/tmdb/trending", &()).await?)
    }
}
