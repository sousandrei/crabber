//! Pooled JSON requests for one configured source. Clone the client to share
//! connection reuse, pacing and outage recovery across callers.

mod error;
mod gate;
mod metrics;
#[cfg(test)]
mod tests;

use std::{num::NonZeroU16, sync::Arc, time::Duration};

use reqwest::{Request, Url};
use serde::{Serialize, de::DeserializeOwned};
use tokio::time::{Instant, timeout_at};

pub use error::Error;
use gate::Gate;
pub use metrics::Metrics;

#[derive(Clone)]
pub struct Client(Arc<Source>);

struct Source {
    name: &'static str,
    base: Url,
    http: reqwest::Client,
    gate: Gate,
    metrics: Metrics,
    timeout: Duration,
}

/// Limits apply to the whole source, across all clones.
#[derive(Clone, Copy)]
pub struct Limits {
    /// Total budget including queue time, retries and response body.
    pub timeout: Duration,
    pub concurrency: NonZeroU16,
    /// Minimum gap between request starts. Zero disables pacing.
    pub spacing: Duration,
}

impl Limits {
    /// Metadata lookups share a ten-second deadline. Providers supply their own quotas.
    #[must_use]
    pub fn metadata(concurrency: NonZeroU16, spacing: Duration) -> Self {
        Self {
            timeout: Duration::from_secs(10),
            concurrency,
            spacing,
        }
    }
}

impl Client {
    /// Construct once per integration. Use a fixed provider name for metrics.
    ///
    /// # Errors
    /// Returns an error for an invalid base URL or transport initialization failure.
    pub fn new(
        name: &'static str,
        base: &str,
        limits: Limits,
        metrics: &Metrics,
    ) -> Result<Self, Error> {
        let base = Url::parse(base).map_err(|_| Error::InvalidUrl)?;
        if !matches!(base.scheme(), "http" | "https")
            || !base.username().is_empty()
            || base.password().is_some()
            || base.query().is_some()
            || base.fragment().is_some()
            || !base.path().ends_with('/')
        {
            return Err(Error::InvalidUrl);
        }

        let http = reqwest::Client::builder()
            .user_agent(concat!("Crabber/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(3))
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .build()?;

        Ok(Self(Arc::new(Source {
            name,
            base,
            http,
            gate: Gate::new(limits),
            metrics: metrics.clone(),
            timeout: limits.timeout,
        })))
    }

    /// Fetch JSON using a relative path and URL-encoded query parameters.
    /// A transient failure allows one retry within the original time budget.
    ///
    /// # Errors
    /// Returns an error for invalid input, transport failure, non-success status or invalid JSON.
    pub async fn get_json<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &impl Serialize,
    ) -> Result<T, Error> {
        let request = self.0.http.get(self.url(path)?).query(query).build()?;
        self.send(request).await
    }

    /// Post a JSON document once. The caller owns any decision to replay it.
    ///
    /// # Errors
    /// Returns an error for invalid input, transport failure, non-success status or invalid JSON.
    pub async fn post_json<T: DeserializeOwned>(
        &self,
        path: &str,
        body: &impl Serialize,
    ) -> Result<T, Error> {
        let request = self.0.http.post(self.url(path)?).json(body).build()?;
        self.send(request).await
    }

    fn url(&self, path: &str) -> Result<Url, Error> {
        let base = &self.0.base;
        let url = base.join(path).map_err(|_| Error::InvalidUrl)?;
        if url.origin() != base.origin()
            || !url.path().starts_with(base.path())
            || !url.username().is_empty()
            || url.password().is_some()
            || url.fragment().is_some()
        {
            return Err(Error::InvalidUrl);
        }
        Ok(url)
    }

    async fn send<T: DeserializeOwned>(&self, request: Request) -> Result<T, Error> {
        let deadline = Instant::now()
            .checked_add(self.0.timeout)
            .ok_or(Error::Deadline)?;
        let retry = if request.method() == reqwest::Method::GET {
            request.try_clone()
        } else {
            None
        };
        let result = self.attempt(request, deadline).await;

        if let Some(request) = retry
            && result.as_ref().is_err_and(Error::is_transient)
            && self.0.gate.can_retry_before(deadline)
        {
            return self.attempt(request, deadline).await;
        }
        result
    }

    async fn attempt<T: DeserializeOwned>(
        &self,
        request: Request,
        deadline: Instant,
    ) -> Result<T, Error> {
        let source = &self.0;
        let permit = timeout_at(deadline, source.gate.enter())
            .await
            .map_err(|_| Error::Deadline)?;
        let start = Instant::now();
        if start >= deadline {
            return Err(Error::Deadline);
        }
        let method = request.method().clone();

        let result = timeout_at(deadline, source.execute(request))
            .await
            .unwrap_or(Err(Error::Deadline));
        permit.finish(result.as_ref().err());

        let elapsed = start.elapsed();
        source.metrics.record(source.name, elapsed, result.is_err());
        tracing::debug!(source = source.name, %method, success = result.is_ok(), elapsed_ms = elapsed.as_secs_f64()*1000.0, "outbound request");
        result
    }
}

impl Source {
    async fn execute<T: DeserializeOwned>(&self, request: Request) -> Result<T, Error> {
        let response = self.http.execute(request).await?;
        if !response.status().is_success() {
            return Err(Error::from_response(&response));
        }
        Ok(response.json().await?)
    }
}
