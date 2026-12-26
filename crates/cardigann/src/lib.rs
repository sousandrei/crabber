//! Read community definitions as data. Never execute scripts or follow arbitrary hosts.
mod html;

use crabber_http::{Budget, Limits, Metrics};
use serde_yaml_ng::Value;
use std::{
    collections::BTreeMap,
    io::{Cursor, Read},
};
use url::Url;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid indexer catalog")]
    Invalid,
    #[error("unsupported definition")]
    Unsupported,
    #[error("source unavailable")]
    Unavailable,
}

#[derive(Clone)]
pub struct Definition {
    pub id: String,
    pub name: String,
    pub language: String,
    pub categories: Vec<String>,
    pub homepage: String,
    pub delay: u64,
    search: Option<html::Search>,
}

impl Definition {
    fn parse(value: &Value) -> Option<Self> {
        let id = value["id"].as_str()?;
        let url = Url::parse(value["links"][0].as_str()?).ok()?;
        if !matches!(url.scheme(), "http" | "https")
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return None;
        }
        let caps = &value["caps"];
        let mut categories: Vec<_> = caps["categorymappings"]
            .as_sequence()
            .into_iter()
            .flatten()
            .filter_map(|m| m["cat"].as_str().map(str::to_owned))
            .collect();
        categories.extend(
            caps["categories"]
                .as_mapping()
                .into_iter()
                .flat_map(|m| m.values())
                .filter_map(|v| v.as_str().map(str::to_owned)),
        );
        categories.sort();
        categories.dedup();
        let search = if value["type"] == "public"
            && value["login"].is_null()
            && value["encoding"]
                .as_str()
                .is_none_or(|s| s.eq_ignore_ascii_case("utf-8"))
        {
            html::Search::parse(&value["search"], &value["settings"])
        } else {
            None
        };
        Some(Self {
            id: id.to_owned(),
            name: value["name"].as_str()?.to_owned(),
            language: value["language"].as_str()?.to_owned(),
            categories,
            homepage: url.into(),
            delay: value["requestDelay"].as_u64().unwrap_or_default(),
            search,
        })
    }

    #[must_use]
    pub fn supported(&self) -> bool {
        self.search.is_some()
    }
}

pub type Catalog = BTreeMap<String, Definition>;

/// # Errors
/// Rejects invalid, empty or oversized archives without extracting any files.
pub fn catalog(bytes: &[u8]) -> Result<Catalog, Error> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| Error::Invalid)?;
    let mut definitions = Catalog::new();
    if archive.len() > 5000 {
        return Err(Error::Invalid);
    }
    let mut total = 0;
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).map_err(|_| Error::Invalid)?;
        let name = file.name().map_err(|_| Error::Invalid)?;
        if !name.contains("/definitions/v11/") || !name.ends_with(".yml") {
            continue;
        }
        let mut data = String::new();
        file.by_ref()
            .take(524_289)
            .read_to_string(&mut data)
            .map_err(|_| Error::Invalid)?;
        total += data.len();
        if total > 32 << 20 || data.len() > 524_288 {
            return Err(Error::Invalid);
        }
        let Ok(value) = serde_yaml_ng::from_str::<Value>(&data) else {
            continue;
        };
        if let Some(def) = Definition::parse(&value)
            && definitions.insert(def.id.clone(), def).is_some()
        {
            return Err(Error::Invalid);
        }
    }
    if !definitions.values().any(Definition::supported) {
        return Err(Error::Invalid);
    }
    Ok(definitions)
}

pub struct Hit {
    pub title: String,
    pub link: String,
    pub size: u64,
    pub seeders: Option<u32>,
}

pub struct Client {
    base: Url,
    http: crabber_http::Client,
    search: html::Search,
}

impl Client {
    /// # Errors
    /// Invalid endpoint or unsupported extraction rules.
    pub fn new(
        definition: &Definition,
        endpoint: &str,
        mut limits: Limits,
        metrics: &Metrics,
        budget: Budget,
    ) -> Result<Self, Error> {
        let search = definition.search.clone().ok_or(Error::Unsupported)?;
        limits.spacing = limits
            .spacing
            .max(std::time::Duration::from_secs(definition.delay));
        let base = Url::parse(endpoint).map_err(|_| Error::Invalid)?;
        let http = crabber_http::Client::with_budget(
            "cardigann",
            base.as_str(),
            limits,
            metrics,
            Some(budget),
        )
        .map_err(|_| Error::Invalid)?;
        Ok(Self { base, http, search })
    }

    /// # Errors
    /// Invalid template or cross-origin link.
    pub fn url(&self, keywords: &str) -> Result<String, Error> {
        self.search.url(&self.base, keywords)
    }

    /// # Errors
    /// Unreachable source or invalid HTML.
    pub async fn search(&self, keywords: &str) -> Result<Vec<Hit>, Error> {
        let bytes = self
            .http
            .get_bytes(&self.url(keywords)?, 8 << 20)
            .await
            .map_err(|_| Error::Unavailable)?;
        self.parse(&bytes)
    }

    /// # Errors
    /// Invalid page encoding or extraction.
    pub fn parse(&self, bytes: &[u8]) -> Result<Vec<Hit>, Error> {
        self.search.extract(
            std::str::from_utf8(bytes).map_err(|_| Error::Invalid)?,
            &self.base,
        )
    }

    /// # Errors
    /// Rejects downloads outside the configured source.
    pub async fn download(&self, url: &str) -> Result<Vec<u8>, Error> {
        self.http
            .get_bytes(url, 16 << 20)
            .await
            .map_err(|_| Error::Unavailable)
    }
}
