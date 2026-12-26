//! qBittorrent Web API client. All clones share one transport and login session.
mod auth;
mod capabilities;
mod metadata;
mod recovery;
mod removal;
mod seeding;
mod sync;
mod tags;
#[cfg(test)]
mod tests;
mod transfer;

use std::{num::NonZeroU16, sync::Arc, time::Duration};

use crabber_http::{Limits, Metrics};
use semver::Version;

use auth::Auth;
pub use auth::Credentials;
pub use capabilities::Capabilities;
pub use metadata::{File, Inspection, Metadata};
pub use seeding::Seeding;
pub use sync::{Changes, Progress};
pub use transfer::{Destination, Selection, Start, Stopped, Torrent};

const DEADLINE: Duration = Duration::from_secs(5);

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("expected nonnegative seeding minutes and a finite nonnegative ratio")]
    InvalidSeeding,
    #[error("invalid or missing qBittorrent credentials")]
    Credentials,
    #[error("qBittorrent rejected authentication")]
    Unauthorized,
    #[error("qBittorrent denied access")]
    Forbidden,
    #[error("expected a qBittorrent Web API response")]
    InvalidResponse,
    #[error("expected a single magnet link or nonempty torrent file")]
    InvalidSource,
    #[error("expected a nonempty selection of distinct files from this torrent")]
    InvalidSelection,
    #[error("this torrent already exists in qBittorrent")]
    AlreadyPresent,
    #[error("qBittorrent did not confirm the requested stopped torrent")]
    Unconfirmed,
    #[error("the torrent state or file selection changed before start")]
    Changed,
    #[error("expected an absolute media directory as seen by qBittorrent")]
    InvalidDestination,
    #[error("qBittorrent cannot find the media directory")]
    MissingDestination,
    #[error("qBittorrent {0} is unsupported, version 5.2 or newer is required")]
    Unsupported(Version),
    #[error(transparent)]
    Http(crabber_http::Error),
}

impl From<crabber_http::Error> for Error {
    fn from(error: crabber_http::Error) -> Self {
        if let crabber_http::Error::Status { status, .. } = &error {
            match status.as_u16() {
                401 => return Self::Unauthorized,
                403 => return Self::Forbidden,
                _ => {}
            }
        }
        Self::Http(error)
    }
}

#[derive(Clone)]
pub struct Client {
    http: crabber_http::Client,
    auth: Arc<Auth>,
    seeding: Seeding,
}

impl Client {
    /// Supply the Web UI base URL, including any reverse proxy prefix.
    ///
    /// # Errors
    /// Fails for invalid settings or transport initialization errors.
    pub fn new(url: &str, credentials: Credentials, metrics: &Metrics) -> Result<Self, Error> {
        let base = format!("{}/", url.trim().trim_end_matches('/'));
        let limits = Limits {
            timeout: DEADLINE,
            concurrency: const { NonZeroU16::new(4).unwrap() },
            spacing: Duration::ZERO,
        };
        let http = crabber_http::Client::new("qbittorrent", &base, limits, metrics)?;
        Ok(Self {
            http,
            auth: Arc::new(Auth::new(credentials)?),
            seeding: Seeding::default(),
        })
    }

    /// Check credentials and compatibility using a read-only application endpoint.
    ///
    /// # Errors
    /// Reports authentication, transport, unexpected response or version errors.
    pub async fn check(&self) -> Result<Version, Error> {
        let body = tokio::time::timeout(DEADLINE, self.get("api/v2/app/version", 128))
            .await
            .map_err(|_| crabber_http::Error::Deadline)??;
        let version = capabilities::version(&body)?;
        if version < Version::new(5, 2, 0) {
            return Err(Error::Unsupported(version));
        }
        Ok(version)
    }

    async fn get(&self, path: &str, limit: usize) -> Result<Vec<u8>, Error> {
        self.query(path, &(), limit).await
    }

    async fn query(
        &self,
        path: &str,
        query: &impl serde::Serialize,
        limit: usize,
    ) -> Result<Vec<u8>, Error> {
        let headers = self.auth.headers(&self.http, None).await?;
        let result = self
            .http
            .get_with_headers(path, query, headers.clone(), limit)
            .await
            .map_err(Error::from);
        // qBittorrent 5.3 returns 403 for an expired session. Renew once on reads only.
        if matches!(result, Err(Error::Unauthorized | Error::Forbidden))
            && headers.contains_key(crabber_http::header::COOKIE)
        {
            let renewed = self
                .auth
                .headers(&self.http, headers.get(crabber_http::header::COOKIE))
                .await?;
            return Ok(self
                .http
                .get_with_headers(path, query, renewed, limit)
                .await?);
        }
        result
    }
}
