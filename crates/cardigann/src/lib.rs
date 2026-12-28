//! Read community definitions as data. Never execute scripts or follow arbitrary hosts.
mod filters;
mod query;
mod response;
mod search;
pub use query::Query;
mod session;
pub use session::Credentials;
use session::{Login, Session};
mod template;
#[cfg(test)]
mod tests;

use crabber_http::{Budget, Limits, Metrics};
use serde_yaml_ng::Value;
use std::{
    collections::BTreeMap,
    io::{Cursor, Read},
};
use url::Url;

#[derive(Debug, Clone, Copy, thiserror::Error)]
pub enum Error {
    #[error("invalid indexer catalog")]
    Invalid,
    #[error("unsupported definition")]
    Unsupported,
    #[error("invalid indexer credentials")]
    Credentials,
    #[error("source unavailable")]
    Unavailable,
}

/// First feature preventing direct search. Catalog entries remain browseable.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Blocker {
    Authentication,
    Encoding,
    Request,
    Response,
    Rows,
    Title,
    Download,
    Size,
}

#[derive(Clone)]
pub struct Definition {
    pub id: String,
    pub name: String,
    pub language: String,
    pub categories: Vec<String>,
    mappings: Vec<(String, String)>,
    pub homepage: String,
    pub delay: std::time::Duration,
    pub access: String,
    pub login_method: Option<String>,
    pub modes: Vec<String>,
    login: Result<Login, Blocker>,
    download: response::Download,
    search: Result<search::Search, Blocker>,
}

impl Definition {
    /// Parse one definition without contacting the source.
    /// # Errors
    /// Malformed YAML or missing catalog metadata.
    pub fn from_yaml(data: &str) -> Result<Self, Error> {
        let value = serde_yaml_ng::from_str::<Value>(data.trim_start_matches('\u{feff}'))
            .map_err(|_| Error::Invalid)?;
        Self::parse(&value).ok_or(Error::Invalid)
    }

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
        let access = value["type"].as_str()?;
        let login_method = value["login"]["method"].as_str().map(str::to_owned);
        let modes = caps["modes"]
            .as_mapping()
            .into_iter()
            .flat_map(|m| m.keys())
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect();
        let login = Login::parse(value);
        let download = response::Download::parse(&value["download"], &value["settings"]);
        let search = if login.is_err() {
            Err(Blocker::Authentication)
        } else if download.is_err() {
            Err(Blocker::Download)
        } else if value["encoding"]
            .as_str()
            .is_some_and(|s| !s.eq_ignore_ascii_case("utf-8"))
        {
            Err(Blocker::Encoding)
        } else {
            search::Search::compile(&value["search"], &value["settings"])
        };
        let delay = std::time::Duration::try_from_secs_f64(
            value["requestDelay"].as_f64().unwrap_or_default(),
        )
        .ok()?;
        Some(Self {
            access: access.to_owned(),
            login_method,
            login,
            download: download.unwrap_or_default(),
            modes,
            id: id.to_owned(),
            name: value["name"].as_str()?.to_owned(),
            language: value["language"].as_str()?.to_owned(),
            categories,
            mappings: query::mappings(caps),
            homepage: url.into(),
            delay,
            search,
        })
    }

    #[must_use]
    pub fn supported(&self) -> bool {
        self.search.is_ok()
    }

    #[must_use]
    pub fn blocker(&self) -> Option<Blocker> {
        self.search.as_ref().err().copied()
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
        let def = Definition::from_yaml(&data)?;
        if definitions.insert(def.id.clone(), def).is_some() {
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
    search_api: Option<(Url, crabber_http::Client)>,
    search: search::Search,
    download: response::Download,
    session: Session,
    mappings: Vec<(String, String)>,
    solver: Option<crabber_http::Client>,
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
        credentials: Credentials,
        solver: Option<crabber_http::Client>,
    ) -> Result<Self, Error> {
        let search = definition.search.clone().map_err(|_| Error::Unsupported)?;
        limits.spacing = limits.spacing.max(definition.delay);
        let base = Url::parse(endpoint).map_err(|_| Error::Invalid)?;
        let login = definition.login.clone().map_err(|_| Error::Unsupported)?;
        // YTS publishes a separate public search API. Pin both origins and keep
        // downloads, credentials and custom endpoints on the configured site.
        let search_api = if definition.id == "yts"
            && base.as_str() == "https://yts.pw/"
            && matches!(login, Login::Public)
        {
            let api = Url::parse("https://movies-api.accel.li/").map_err(|_| Error::Invalid)?;
            let client = crabber_http::Client::with_budget(
                "cardigann",
                api.as_str(),
                limits,
                metrics,
                Some(budget.clone()),
            )
            .map_err(|_| Error::Invalid)?;
            Some((api, client))
        } else {
            None
        };
        let http = crabber_http::Client::with_budget(
            "cardigann",
            base.as_str(),
            limits,
            metrics,
            Some(budget),
        )
        .map_err(|_| Error::Invalid)?;
        if solver.is_some() && matches!(login, Login::Api(..)) {
            return Err(Error::Unsupported);
        }
        let session = Session::new(login, credentials)?;
        Ok(Self {
            base,
            http,
            search_api,
            search,
            session,
            mappings: definition.mappings.clone(),
            download: definition.download.clone(),
            solver,
        })
    }

    fn search_origin(&self) -> (&Url, &crabber_http::Client) {
        self.search_api
            .as_ref()
            .map_or((&self.base, &self.http), |(url, http)| (url, http))
    }

    /// # Errors
    /// Invalid template or cross-origin link.
    pub fn url(&self, keywords: &str) -> Result<String, Error> {
        self.search.url(self.search_origin().0, keywords)
    }

    /// # Errors
    /// Unreachable source or invalid HTML.
    pub async fn search(&self, keywords: &str) -> Result<Vec<Hit>, Error> {
        self.search_query(&Query {
            keywords,
            ..Default::default()
        })
        .await
    }

    /// # Errors
    /// Invalid search parameters, transport failure or malformed response.
    pub async fn search_query(&self, query: &Query<'_>) -> Result<Vec<Hit>, Error> {
        let (origin, http) = self.search_origin();
        let urls = self.search.urls(origin, query, &self.mappings)?;
        let mut seen = std::collections::HashSet::new();
        let mut results = Vec::new();
        for url in urls {
            let hits = self.parse(&self.page(http, &url).await?)?;
            results.extend(hits.into_iter().filter(|hit| seen.insert(hit.link.clone())));
        }
        Ok(results)
    }

    async fn page(&self, http: &crabber_http::Client, url: &str) -> Result<Vec<u8>, Error> {
        if let Some(solver) = &self.solver {
            self.session.solved(http, solver, url).await
        } else {
            self.session.get(http, url, 8 << 20).await
        }
    }

    /// # Errors
    /// Invalid page encoding or extraction.
    pub fn parse(&self, bytes: &[u8]) -> Result<Vec<Hit>, Error> {
        self.search.extract(
            std::str::from_utf8(bytes).map_err(|_| Error::Invalid)?,
            &self.base,
        )
    }

    /// Resolve a candidate only after selection. A details page may produce a magnet.
    /// # Errors
    /// Invalid or off-origin links, unavailable pages or incompatible markup.
    pub async fn resolve(&self, link: &str) -> Result<String, Error> {
        let url = response::safe_link(&self.base, link).ok_or(Error::Invalid)?;
        if self.download.direct() || url.starts_with("magnet:?") {
            return Ok(url);
        }
        let body = self.page(&self.http, &url).await?;
        self.download.resolve(
            &self.base,
            &url,
            std::str::from_utf8(&body).map_err(|_| Error::Invalid)?,
        )
    }

    /// # Errors
    /// Rejects downloads outside the configured source.
    pub async fn download(&self, url: &str) -> Result<Vec<u8>, Error> {
        self.session.get(&self.http, url, 16 << 20).await
    }
}
