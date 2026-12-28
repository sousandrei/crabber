//! Anonymous, audience-scoped anime queries against `AniList`.
mod credits;
pub use credits::Credits;
mod media;
#[cfg(test)]
mod tests;

use std::{num::NonZeroU32, time::Duration};

use crabber_http::{Limits, Metrics};
use serde::{
    Deserialize, Serialize,
    de::{DeserializeOwned, IgnoredAny},
};

pub use media::{Anime, Cover, Format, StartDate, Titles};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Http(#[from] crabber_http::Error),
    #[error("AniList returned GraphQL errors or missing data")]
    GraphQl,
    #[error("AniList returned a different anime than requested")]
    MismatchedId,
}

#[derive(Clone)]
pub struct Client(crabber_http::Client);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Request<V> {
    variables: V,
    query: &'static str,
}

#[derive(Deserialize)]
struct Response<T> {
    data: Option<T>,
    errors: Option<Vec<IgnoredAny>>,
}

#[derive(Deserialize)]
struct Search {
    page: Page,
}

#[derive(Deserialize)]
struct Page {
    media: Vec<Anime>,
}

#[derive(Deserialize)]
struct Details {
    media: Option<Anime>,
}

impl Client {
    /// Share the observed 30 requests per minute budget across searches and lookups.
    ///
    /// # Errors
    /// Fails if the HTTP transport cannot be initialized.
    pub fn new(mut limits: Limits, metrics: &Metrics) -> Result<Self, Error> {
        limits.spacing = limits.spacing.max(Duration::from_secs(2));
        Self::at("https://graphql.anilist.co/", limits, metrics)
    }

    fn at(base: &str, limits: Limits, metrics: &Metrics) -> Result<Self, Error> {
        Ok(Self(crabber_http::Client::new(
            "anilist", base, limits, metrics,
        )?))
    }

    async fn execute<T: DeserializeOwned>(
        &self,
        query: &'static str,
        variables: impl Serialize,
    ) -> Result<T, Error> {
        let request = Request { variables, query };
        let response: Response<T> = self.0.post_json("", &request).await?;
        if response.errors.is_some_and(|errors| !errors.is_empty()) {
            return Err(Error::GraphQl);
        }
        response.data.ok_or(Error::GraphQl)
    }

    /// # Errors
    /// Returns transport or GraphQL errors for the requested adult feed.
    pub async fn adult_feed(&self, upcoming: bool) -> Result<Vec<Anime>, Error> {
        #[derive(Serialize)]
        struct Variables {
            sort: [&'static str; 1],
            #[serde(skip_serializing_if = "Option::is_none")]
            status: Option<&'static str>,
        }
        let variables = Variables {
            sort: [if upcoming {
                "POPULARITY_DESC"
            } else {
                "TRENDING_DESC"
            }],
            status: upcoming.then_some("NOT_YET_RELEASED"),
        };
        let mut result: Search = self
            .execute(
                concat!(
                    include_str!("feed.graphql"),
                    "\n",
                    include_str!("anime.graphql")
                ),
                variables,
            )
            .await?;
        result
            .page
            .media
            .retain(|anime| anime.is_adult == Some(true));
        Ok(result.page.media)
    }

    /// # Errors
    /// Returns HTTP, decoding or GraphQL errors, including partial responses.
    pub async fn search(&self, term: &str, adult: bool) -> Result<Vec<Anime>, Error> {
        #[derive(Serialize)]
        struct Variables<'a> {
            term: &'a str,
            adult: bool,
        }

        let term = term.trim();
        if term.is_empty() {
            return Ok(Vec::new());
        }

        let mut result: Search = self
            .execute(
                concat!(
                    include_str!("search.graphql"),
                    "\n",
                    include_str!("anime.graphql")
                ),
                Variables { term, adult },
            )
            .await?;
        result
            .page
            .media
            .retain(|anime| anime.is_adult == Some(adult));
        Ok(result.page.media)
    }

    /// # Errors
    /// Returns HTTP, decoding and GraphQL errors or a mismatched identity.
    pub async fn details(&self, id: NonZeroU32, adult: bool) -> Result<Option<Anime>, Error> {
        #[derive(Serialize)]
        struct Variables {
            id: NonZeroU32,
            adult: bool,
        }

        let result: Details = self
            .execute(
                concat!(
                    include_str!("details.graphql"),
                    "\n",
                    include_str!("anime.graphql")
                ),
                Variables { id, adult },
            )
            .await?;
        if result.media.as_ref().is_some_and(|anime| anime.id != id) {
            return Err(Error::MismatchedId);
        }

        Ok(result.media.filter(|anime| anime.is_adult == Some(adult)))
    }
}
