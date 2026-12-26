//! Direct Newznab and Torznab clients. Never expose API keys or download URLs in diagnostics.
mod xml;
use crabber_http::{Budget, Limits, Metrics, header};
use url::Url;
pub use xml::{Capabilities, valid_nzb};

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    Torrent,
    Usenet,
}

#[derive(Clone, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Query {
    pub title: String,
    pub year: Option<u16>,
    pub imdb: Option<String>,
    pub tmdb: Option<u64>,
    pub tvdb: Option<u64>,
    pub season: Option<u32>,
    pub episode: Option<u32>,
    pub category: u32,
}

impl Query {
    #[must_use]
    pub fn keywords(&self) -> String {
        match (self.season, self.episode) {
            (Some(s), Some(e)) => format!("{} S{s:02}E{e:02}", self.title),
            (Some(s), None) => format!("{} S{s:02}", self.title),
            _ => self.title.clone(),
        }
    }
}

#[derive(Clone)]
pub struct Release {
    pub title: String,
    pub link: String,
    pub size: u64,
    pub seeders: Option<u32>,
    pub ids: Vec<(String, String)>,
}

#[derive(Debug, thiserror::Error, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    #[error("indexer credentials rejected")]
    Credentials,
    #[error("indexer quota exceeded")]
    Limited,
    #[error("invalid indexer response")]
    Invalid,
    #[error("unsupported indexer query")]
    Unsupported,
    #[error("indexer unavailable")]
    Unavailable,
}

impl From<crabber_http::Error> for Error {
    fn from(error: crabber_http::Error) -> Self {
        match error {
            crabber_http::Error::Status { status, .. } if matches!(status.as_u16(), 401 | 403) => {
                Self::Credentials
            }
            crabber_http::Error::Status { status, .. } if status.as_u16() == 429 => Self::Limited,
            crabber_http::Error::InvalidUrl | crabber_http::Error::TooLarge => Self::Invalid,
            _ => Self::Unavailable,
        }
    }
}

pub const NZBGEEK: &str = "https://api.nzbgeek.info/api";
pub struct Client {
    http: crabber_http::Client,
    endpoint: String,
    key: Option<String>,
}

impl Client {
    /// # Errors
    /// Invalid endpoint or HTTP configuration.
    pub fn new(
        endpoint: &str,
        key: Option<String>,
        limits: Limits,
        metrics: &Metrics,
        budget: Budget,
    ) -> Result<Self, Error> {
        let url = Url::parse(endpoint).map_err(|_| Error::Invalid)?;
        if url.query().is_some()
            || url.fragment().is_some()
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err(Error::Invalid);
        }
        let base = url.join("/").map_err(|_| Error::Invalid)?;
        Ok(Self {
            http: crabber_http::Client::with_budget(
                "znab",
                base.as_str(),
                limits,
                metrics,
                Some(budget),
            )?,
            endpoint: url.into(),
            key,
        })
    }

    async fn call(&self, mut params: Vec<(&str, String)>) -> Result<Vec<u8>, Error> {
        if let Some(key) = &self.key {
            params.push(("apikey", key.clone()));
        }
        let body = self
            .http
            .get_with_headers(&self.endpoint, &params, header::HeaderMap::new(), 8 << 20)
            .await?;
        xml::check(&body)?;
        Ok(body)
    }

    /// # Errors
    /// Invalid credentials, transport failure or malformed capabilities.
    pub async fn capabilities(&self) -> Result<Capabilities, Error> {
        xml::caps(&self.call(vec![("t", "caps".into())]).await?)
    }

    /// # Errors
    /// Unsupported query, credential, transport or feed failure.
    pub async fn search(&self, caps: &Capabilities, query: &Query) -> Result<Vec<Release>, Error> {
        xml::results(&self.call(caps.parameters(query)?).await?, &self.endpoint)
    }

    /// # Errors
    /// Rejects off-origin, oversized or unavailable downloads.
    pub async fn download(&self, link: &str) -> Result<Vec<u8>, Error> {
        Ok(self.http.get_bytes(link, 16 << 20).await?)
    }
}
