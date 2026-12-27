//! Typed access to Sonarr's hosted Skyhook catalog.
mod show;
#[cfg(test)]
mod tests;

use std::num::NonZeroU32;

use crabber_http::{Limits, Metrics};

pub use show::{Actor, Episode, Image, Rating, Season, Show};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Http(#[from] crabber_http::Error),
    #[error("Skyhook returned a different TVDB series than requested")]
    MismatchedSeries,
}

#[derive(Clone)]
pub struct Client(crabber_http::Client);

impl Client {
    /// # Errors
    /// Fails if the HTTP transport cannot be initialized.
    pub fn new(limits: Limits, metrics: &Metrics) -> Result<Self, Error> {
        Self::at("https://skyhook.sonarr.tv/v2/tvdb/", limits, metrics)
    }

    fn at(base: &str, limits: Limits, metrics: &Metrics) -> Result<Self, Error> {
        Ok(Self(crabber_http::Client::new(
            "skyhook", base, limits, metrics,
        )?))
    }

    /// Search by title or a provider-qualified term such as `tmdb:95396`.
    ///
    /// # Errors
    /// Returns transport, status and response decoding errors.
    pub async fn search(&self, term: &str) -> Result<Vec<Show>, Error> {
        let term = term.trim();
        if term.is_empty() {
            return Ok(Vec::new());
        }

        let query = [("language", "eng"), ("term", term)];
        Ok(self.0.get_json("search/", &query).await?)
    }

    /// Fetch one series using TVDB official episode ordering.
    ///
    /// # Errors
    /// Fails for a mismatched series, HTTP failure or invalid response.
    pub async fn details(&self, id: NonZeroU32) -> Result<Show, Error> {
        let path = format!("shows/eng/{id}/official");
        let show: Show = self.0.get_json(&path, &()).await?;
        if show.tvdb_id != id
            || show
                .episodes
                .iter()
                .any(|e| e.tvdb_show_id.is_some_and(|parent| parent != id))
        {
            return Err(Error::MismatchedSeries);
        }
        Ok(show)
    }
}
