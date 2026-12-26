//! qBittorrent Web API client. All clones share one transport and login session.
mod auth;
#[cfg(test)]
mod tests;

use std::{num::NonZeroU16, sync::Arc, time::Duration};

use crabber_http::{Limits, Metrics};
use semver::Version;

use auth::Auth;
pub use auth::Credentials;

const DEADLINE: Duration = Duration::from_secs(5);

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid or missing qBittorrent credentials")]
    Credentials,
    #[error("qBittorrent rejected authentication")]
    Unauthorized,
    #[error("qBittorrent denied access")]
    Forbidden,
    #[error("expected a qBittorrent Web API response")]
    InvalidResponse,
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
        })
    }

    /// Check credentials and compatibility using a read-only application endpoint.
    ///
    /// # Errors
    /// Reports authentication, transport, unexpected response or version errors.
    pub async fn check(&self) -> Result<Version, Error> {
        let body = tokio::time::timeout(DEADLINE, self.get("api/v2/app/version"))
            .await
            .map_err(|_| crabber_http::Error::Deadline)??;
        let text = std::str::from_utf8(&body)
            .map_err(|_| Error::InvalidResponse)?
            .trim();
        let version = Version::parse(text.strip_prefix('v').unwrap_or(text))
            .map_err(|_| Error::InvalidResponse)?;
        if version < Version::new(5, 2, 0) {
            return Err(Error::Unsupported(version));
        }
        Ok(version)
    }

    async fn get(&self, path: &str) -> Result<Vec<u8>, Error> {
        let headers = self.auth.headers(&self.http, None).await?;
        let result = self
            .http
            .get_with_headers(path, headers.clone(), 128)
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
            return Ok(self.http.get_with_headers(path, renewed, 128).await?);
        }
        result
    }
}
