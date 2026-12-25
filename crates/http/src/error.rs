use std::time::{Duration, SystemTime};

use reqwest::{Response, StatusCode, header::RETRY_AFTER};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("expected an HTTP(S) base URL ending in / and a path inside that source")]
    InvalidUrl,
    #[error("response body exceeds the byte limit")]
    TooLarge,
    #[error("source request deadline elapsed")]
    Deadline,
    #[error("source returned HTTP {status}")]
    Status {
        status: StatusCode,
        retry_after: Option<Duration>,
    },
    #[error("HTTP request failed: {0}")]
    Request(#[source] reqwest::Error),
}

impl From<reqwest::Error> for Error {
    fn from(error: reqwest::Error) -> Self {
        Self::Request(error.without_url())
    }
}

impl Error {
    pub(crate) fn from_response(response: &Response) -> Self {
        let retry_after = response
            .headers()
            .get(RETRY_AFTER)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| retry_delay(value, SystemTime::now()));
        Self::Status {
            status: response.status(),
            retry_after,
        }
    }

    #[must_use]
    pub fn is_transient(&self) -> bool {
        match self {
            Self::InvalidUrl | Self::TooLarge => false,
            Self::Deadline => true,
            Self::Request(error) => error.is_timeout() || error.is_connect() || error.is_body(),
            Self::Status { status, .. } => {
                matches!(status.as_u16(), 408 | 429 | 500 | 502 | 503 | 504)
            }
        }
    }
}

fn retry_delay(value: &str, now: SystemTime) -> Option<Duration> {
    if let Ok(seconds) = value.parse() {
        return Some(Duration::from_secs(seconds));
    }
    let date = httpdate::parse_http_date(value).ok()?;
    Some(date.duration_since(now).unwrap_or_default())
}

#[test]
fn retry_after_accepts_seconds_and_http_dates() {
    let now = SystemTime::UNIX_EPOCH;
    assert_eq!(retry_delay("15", now), Some(Duration::from_secs(15)));
    assert_eq!(
        retry_delay("Thu, 01 Jan 1970 00:01:00 GMT", now),
        Some(Duration::from_secs(60))
    );
    assert_eq!(retry_delay("invalid", now), None);
}
