//! Read-only TMDB v3 homepage lists.
#[cfg(test)]
mod tests;

use std::num::NonZeroU32;

use crabber_http::{Limits, Metrics};
pub mod series;
use serde::Deserialize;
use time::Date;

pub struct ApiKey(String);

impl ApiKey {
    #[must_use]
    pub fn parse(value: String) -> Option<Self> {
        (!value.is_empty() && value.bytes().all(|b| b.is_ascii_alphanumeric()))
            .then_some(Self(value))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, Deserialize)]
pub enum Feed {
    TrendingMovies,
    TrendingSeries,
    UpcomingMovies,
    UpcomingSeries,
}

#[derive(Debug, Deserialize)]
pub struct Entry {
    pub id: NonZeroU32,
    pub adult: Option<bool>,
    #[serde(alias = "name")]
    pub title: Option<String>,
    #[serde(alias = "original_name")]
    pub original_title: Option<String>,
    pub original_language: Option<String>,
    pub overview: Option<String>,
    #[serde(alias = "first_air_date")]
    pub release_date: Option<String>,
    pub poster_path: Option<String>,
    pub backdrop_path: Option<String>,
}

#[derive(Deserialize)]
struct Page {
    results: Vec<Entry>,
}

pub struct Client {
    http: crabber_http::Client,
    key: ApiKey,
}

impl Client {
    /// # Errors
    /// Fails if the HTTP transport cannot be initialized.
    pub fn new(
        key: ApiKey,
        limits: Limits,
        metrics: &Metrics,
    ) -> Result<Self, crabber_http::Error> {
        Self::at("https://api.themoviedb.org/3/", key, limits, metrics)
    }

    fn at(
        base: &str,
        key: ApiKey,
        limits: Limits,
        metrics: &Metrics,
    ) -> Result<Self, crabber_http::Error> {
        Ok(Self {
            http: crabber_http::Client::new("tmdb", base, limits, metrics)?,
            key,
        })
    }

    /// Fetch the first page in provider order. Upcoming series use premiere dates.
    ///
    /// # Errors
    /// Returns transport, status and response decoding errors.
    pub async fn list(&self, feed: Feed, from: Date) -> Result<Vec<Entry>, crabber_http::Error> {
        let mut query = vec![("api_key", self.key.0.as_str())];
        let date = from.to_string();
        let path = match feed {
            Feed::TrendingMovies => "trending/movie/day",
            Feed::TrendingSeries => "trending/tv/day",
            Feed::UpcomingMovies | Feed::UpcomingSeries => {
                query.extend([("include_adult", "false"), ("sort_by", "popularity.desc")]);
                if feed == Feed::UpcomingMovies {
                    query.push(("primary_release_date.gte", &date));
                    "discover/movie"
                } else {
                    query.push(("first_air_date.gte", &date));
                    "discover/tv"
                }
            }
        };

        let mut page: Page = self.http.get_json(path, &query).await?;
        page.results.retain(|entry| entry.adult == Some(false));
        Ok(page.results)
    }
}
