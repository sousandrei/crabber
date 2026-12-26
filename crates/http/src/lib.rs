//! Pooled JSON requests for one configured source. Clone the client to share
//! connection reuse, pacing and outage recovery across callers.

mod error;
mod gate;
mod metrics;
mod submission;
#[cfg(test)]
mod tests;

use std::{num::NonZeroU16, sync::Arc, time::Duration};

use reqwest::{Request, Url};
use serde::{Serialize, de::DeserializeOwned};
use tokio::time::{Instant, timeout_at};

pub use error::Error;
use gate::Gate;
pub use metrics::Metrics;
pub use reqwest::header;
pub use submission::Reply;

#[derive(Clone)]
pub struct Client(Arc<Source>);

struct Source {
    name: &'static str,
    base: Url,
    http: reqwest::Client,
    gate: Gate,
    shared: Option<Budget>,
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

/// An admission budget shared across sources. Backoff remains source-specific.
#[derive(Clone)]
pub struct Budget(Arc<Gate>);

impl Budget {
    #[must_use]
    pub fn new(concurrency: NonZeroU16, spacing: Duration) -> Self {
        Self(Arc::new(Gate::new(Limits::metadata(concurrency, spacing))))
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
        Self::with_budget(name, base, limits, metrics, None)
    }

    /// # Errors
    /// Invalid source URL or transport initialization error.
    pub fn with_budget(
        name: &'static str,
        base: &str,
        limits: Limits,
        metrics: &Metrics,
        shared: Option<Budget>,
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
            shared,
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
        self.send(request, ResponsePolicy::Success, decode_json)
            .await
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
        self.send(request, ResponsePolicy::Success, decode_json)
            .await
    }

    /// Download a bounded body, including responses without a length header.
    ///
    /// # Errors
    /// Fails for invalid URLs, HTTP failures or bodies larger than the limit.
    pub async fn get_bytes(&self, path: &str, limit: usize) -> Result<Vec<u8>, Error> {
        self.get_with_headers(path, &(), header::HeaderMap::new(), limit)
            .await
    }

    /// Fetch a bounded response with caller-supplied headers on this source only.
    ///
    /// # Errors
    /// Fails for invalid URLs, HTTP failures or bodies larger than the limit.
    pub async fn get_with_headers(
        &self,
        path: &str,
        query: &impl Serialize,
        headers: header::HeaderMap,
        limit: usize,
    ) -> Result<Vec<u8>, Error> {
        let request = self
            .0
            .http
            .get(self.url(path)?)
            .query(query)
            .headers(headers)
            .build()?;
        self.send(request, ResponsePolicy::Success, |response| {
            bounded(response, limit)
        })
        .await
    }

    /// Submit a login form once and return the response headers for session handling.
    ///
    /// # Errors
    /// Returns URL, form encoding, transport or HTTP status errors.
    pub async fn login_form(
        &self,
        path: &str,
        form: &impl Serialize,
    ) -> Result<header::HeaderMap, Error> {
        let request = self
            .0
            .http
            .post(self.url(path)?)
            .header(header::ORIGIN, self.0.base.origin().ascii_serialization())
            .form(form)
            .build()?;

        self.send(request, ResponsePolicy::Login, |response| async move {
            Ok(response.headers().clone())
        })
        .await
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

    async fn send<T, F: Future<Output = Result<T, Error>>>(
        &self,
        request: Request,
        policy: ResponsePolicy,
        decode: impl Fn(reqwest::Response) -> F,
    ) -> Result<T, Error> {
        let deadline = Instant::now()
            .checked_add(self.0.timeout)
            .ok_or(Error::Deadline)?;
        let retry = if request.method() == reqwest::Method::GET {
            request.try_clone()
        } else {
            None
        };
        let result = self.attempt(request, deadline, policy, &decode).await;

        if let Some(request) = retry
            && result.as_ref().is_err_and(Error::is_transient)
            && self.0.gate.can_retry_before(deadline)
        {
            return self.attempt(request, deadline, policy, &decode).await;
        }
        result
    }

    async fn attempt<T, F: Future<Output = Result<T, Error>>>(
        &self,
        request: Request,
        deadline: Instant,
        policy: ResponsePolicy,
        decode: &impl Fn(reqwest::Response) -> F,
    ) -> Result<T, Error> {
        let source = &self.0;
        let permit = timeout_at(deadline, source.gate.enter())
            .await
            .map_err(|_| Error::Deadline)?;
        let _shared = match &source.shared {
            Some(budget) => Some(
                timeout_at(deadline, budget.0.enter())
                    .await
                    .map_err(|_| Error::Deadline)?,
            ),
            None => None,
        };
        let start = Instant::now();
        if start >= deadline {
            return Err(Error::Deadline);
        }
        let method = request.method().clone();

        let result = timeout_at(deadline, source.execute(request, policy, decode))
            .await
            .unwrap_or(Err(Error::Deadline));
        permit.finish(result.as_ref().err());

        let elapsed = start.elapsed();
        source.metrics.record(source.name, elapsed, result.is_err());
        tracing::debug!(source = source.name, %method, success = result.is_ok(), elapsed_ms = elapsed.as_secs_f64()*1000.0, "outbound request");
        result
    }
}

#[derive(Clone, Copy)]
enum ResponsePolicy {
    Success,
    Login,
}

impl Source {
    async fn execute<T, F: Future<Output = Result<T, Error>>>(
        &self,
        request: Request,
        policy: ResponsePolicy,
        decode: &impl Fn(reqwest::Response) -> F,
    ) -> Result<T, Error> {
        let response = self.http.execute(request).await?;
        // Some logins issue a session cookie on redirect. Never follow the Location.
        let login_redirect = matches!(policy, ResponsePolicy::Login)
            && matches!(response.status().as_u16(), 302 | 303)
            && response.headers().contains_key(header::SET_COOKIE);

        if !response.status().is_success() && !login_redirect {
            return Err(Error::from_response(&response));
        }
        decode(response).await
    }
}

async fn decode_json<T: DeserializeOwned>(response: reqwest::Response) -> Result<T, Error> {
    Ok(response.json().await?)
}

async fn bounded(mut response: reqwest::Response, limit: usize) -> Result<Vec<u8>, Error> {
    if response
        .content_length()
        .is_some_and(|size| size > limit as u64)
    {
        return Err(Error::TooLarge);
    }

    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if chunk.len() > limit - bytes.len() {
            return Err(Error::TooLarge);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}
