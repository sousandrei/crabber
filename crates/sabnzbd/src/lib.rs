//! Authenticated `SABnzbd` API. Mutations never replay after a transport error.
mod status;

use crabber_http::{Limits, Metrics};
use serde::Deserialize;
use serde_json::Value;
pub use status::{Observation, Slot};
use std::{num::NonZeroU16, time::Duration};

const LIMIT: usize = 2 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("SABnzbd requires a valid full API key")]
    Credentials,
    #[error("unexpected SABnzbd response")]
    Invalid,
    #[error("SABnzbd rejected the operation")]
    Rejected,
    #[error("multiple jobs match this submission")]
    Ambiguous,
    #[error(transparent)]
    Transport(crabber_http::Error),
}

impl From<crabber_http::Error> for Error {
    fn from(error: crabber_http::Error) -> Self {
        if let crabber_http::Error::Status { status, .. } = &error
            && matches!(status.as_u16(), 401 | 403)
        {
            return Self::Credentials;
        }
        Self::Transport(error)
    }
}

#[derive(Clone)]
pub struct Client {
    http: crabber_http::Client,
    key: String,
}

fn decode(bytes: &[u8]) -> Result<Value, Error> {
    let value: Value = serde_json::from_slice(bytes).map_err(|_| Error::Invalid)?;
    if let Some(message) = value["error"].as_str()
        && message.to_ascii_lowercase().contains("key")
    {
        return Err(Error::Credentials);
    }
    if value["status"] == false || value.get("error").is_some() {
        return Err(Error::Rejected);
    }
    Ok(value)
}

fn valid(id: &str) -> bool {
    uuid::Uuid::try_parse(id).is_ok()
        || id.strip_prefix("SABnzbd_nzo_").is_some_and(|s| {
            !s.is_empty()
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        })
}

impl Client {
    /// # Errors
    /// Invalid URL, key or HTTP configuration.
    pub fn new(url: &str, key: String, metrics: &Metrics) -> Result<Self, Error> {
        if key.trim().is_empty() {
            return Err(Error::Credentials);
        }
        let base = format!("{}/", url.trim().trim_end_matches('/'));
        let limits = Limits {
            timeout: Duration::from_secs(10),
            concurrency: const { NonZeroU16::new(4).unwrap() },
            spacing: Duration::ZERO,
        };
        Ok(Self {
            http: crabber_http::Client::new("sabnzbd", &base, limits, metrics)?,
            key,
        })
    }

    async fn request(&self, mode: &str, fields: &[(&str, &str)]) -> Result<Value, Error> {
        let mut form = vec![
            ("mode", mode),
            ("output", "json"),
            ("apikey", self.key.as_str()),
        ];
        form.extend_from_slice(fields);
        let reply = self
            .http
            .post_form("api", &form, crabber_http::header::HeaderMap::new(), LIMIT)
            .await?;
        decode(&reply.body)
    }

    /// Resolve the absolute output directory, including relative `SABnzbd` settings.
    ///
    /// # Errors
    /// Returns authentication, connection or malformed response errors.
    pub async fn completed_folder(&self) -> Result<String, Error> {
        let response = self.request("fullstatus", &[]).await?;
        response["status"]["completedir"]
            .as_str()
            .filter(|path| !path.trim().is_empty())
            .map(str::to_owned)
            .ok_or(Error::Invalid)
    }

    /// Check queue access, which requires more than the upload-only key.
    /// # Errors
    /// Returns authentication, response or transport errors.
    pub async fn check(&self) -> Result<(), Error> {
        let value = self.request("queue", &[("limit", "1")]).await?;
        value["queue"]["slots"].as_array().ok_or(Error::Invalid)?;
        Ok(())
    }

    /// # Errors
    /// The caller must reconcile an ambiguous response before considering a retry.
    pub async fn submit(&self, name: &str, nzb: Vec<u8>) -> Result<String, Error> {
        if nzb.is_empty()
            || name.is_empty()
            || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err(Error::Rejected);
        }
        let fields = [
            ("mode", "addfile"),
            ("output", "json"),
            ("apikey", self.key.as_str()),
            ("nzbname", name),
        ];
        let reply = self
            .http
            .upload_form("api", &fields, "nzbfile", format!("{name}.nzb"), nzb, LIMIT)
            .await?;
        let value = decode(&reply.body)?;
        let [id] = value["nzo_ids"]
            .as_array()
            .ok_or(Error::Invalid)?
            .as_slice()
        else {
            return Err(Error::Ambiguous);
        };
        id.as_str()
            .filter(|id| valid(id))
            .map(str::to_owned)
            .ok_or(Error::Invalid)
    }

    /// Only the client's unfinished queue data can be removed with the job.
    /// Completed files always require separate ownership checks.
    /// # Errors
    /// Invalid job ID, rejected deletion or communication failure.
    pub async fn remove(&self, id: &str, history: bool) -> Result<(), Error> {
        if !valid(id) {
            return Err(Error::Invalid);
        }
        let (mode, files) = if history {
            ("history", "0")
        } else {
            ("queue", "1")
        };
        let reply = self
            .request(
                mode,
                &[
                    ("name", "delete"),
                    ("value", id),
                    ("del_files", files),
                    ("archive", "0"),
                ],
            )
            .await?;
        if reply["status"] != true {
            return Err(Error::Invalid);
        }
        Ok(())
    }
}
