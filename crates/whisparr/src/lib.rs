//! Typed access to the TPDB movie and Stash scene catalogs on Whisparr v4.
mod entry;
mod extras;
pub use extras::Extras;
#[cfg(test)]
mod tests;

use crabber_http::{Limits, Metrics};
use uuid::Uuid;

use entry::Record;
pub use entry::{Entry, Image};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Catalog {
    Movies,
    Scenes,
}

impl Catalog {
    fn path(self) -> &'static str {
        match self {
            Self::Movies => "tpdb/movie",
            Self::Scenes => "scene",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Id {
    Movie(Uuid),
    Scene(Uuid),
}

impl Id {
    #[must_use]
    pub fn catalog(self) -> Catalog {
        match self {
            Self::Movie(_) => Catalog::Movies,
            Self::Scene(_) => Catalog::Scenes,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Http(#[from] crabber_http::Error),
    #[error("Whisparr returned a missing or mismatched catalog identity")]
    MismatchedId,
}

#[derive(Clone)]
pub struct Client(crabber_http::Client);

impl Client {
    /// Share a single transport and request budget across both catalogs.
    ///
    /// # Errors
    /// Fails if the HTTP transport cannot be initialized.
    pub fn new(limits: Limits, metrics: &Metrics) -> Result<Self, Error> {
        Self::at("https://api.whisparr.com/v4/", limits, metrics)
    }

    fn at(base: &str, limits: Limits, metrics: &Metrics) -> Result<Self, Error> {
        Ok(Self(crabber_http::Client::new(
            "whisparr", base, limits, metrics,
        )?))
    }

    /// # Errors
    /// Returns HTTP and decoding errors.
    pub async fn search(&self, catalog: Catalog, term: &str) -> Result<Vec<Entry>, Error> {
        let term = term.trim();
        if term.is_empty() {
            return Ok(Vec::new());
        }

        let path = format!("{}/search", catalog.path());
        let rows: Vec<Record> = self.0.get_json(&path, &[("q", term)]).await?;
        Ok(rows
            .into_iter()
            .filter_map(|row| row.entry(catalog))
            .collect())
    }

    /// Deleted entries are unavailable.
    ///
    /// # Errors
    /// Returns HTTP, decoding and catalog identity errors.
    pub async fn details(&self, id: Id) -> Result<Option<Entry>, Error> {
        let catalog = id.catalog();
        let (Id::Movie(value) | Id::Scene(value)) = id;
        let path = format!("{}/{value}", catalog.path());
        let row: Record = self.0.get_json(&path, &()).await?;
        if row.identity() != Some(id) {
            return Err(Error::MismatchedId);
        }

        Ok(row.entry(catalog))
    }
}
