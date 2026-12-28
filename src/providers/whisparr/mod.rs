//! Adult movie and scene discovery. Never query these catalogs in general mode.
mod normalize;
#[cfg(test)]
mod tests;

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use crabber_http::{Limits, Metrics};
use whisparr::Client;
pub use whisparr::{Catalog, Id};

use super::{Mode, ProviderResult, Source, store_for};
use crate::{
    CatalogError, Database,
    media::{InvalidId, Title},
};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Provider(#[from] whisparr::Error),
    #[error(transparent)]
    Catalog(#[from] CatalogError),
    #[error(transparent)]
    Identifier(#[from] InvalidId),
    #[error("adult browsing is disabled")]
    AdultDisabled,
}

pub struct Whisparr {
    pub(crate) client: Client,
    database: Arc<Database>,
    pub(crate) adult_enabled: Arc<AtomicBool>,
}

impl Whisparr {
    /// # Errors
    /// Fails if the HTTP transport cannot be initialized.
    pub fn new(database: Arc<Database>, limits: Limits, metrics: &Metrics) -> Result<Self, Error> {
        Ok(Self {
            client: Client::new(limits, metrics)?,
            database,
            adult_enabled: Arc::default(),
        })
    }

    /// Apply the administrator's setting separately from the active browsing mode.
    pub fn set_adult_enabled(&mut self, enabled: bool) {
        self.adult_enabled.store(enabled, Ordering::Relaxed);
    }

    fn active(&self, mode: Mode) -> Result<bool, Error> {
        match mode {
            Mode::General => Ok(false),
            Mode::Adult if self.adult_enabled.load(Ordering::Relaxed) => Ok(true),
            Mode::Adult => Err(Error::AdultDisabled),
        }
    }

    /// # Errors
    /// Fails for disabled adult browsing, provider errors or catalog errors.
    pub async fn search(
        &self,
        catalog: Catalog,
        term: &str,
        mode: Mode,
    ) -> Result<Vec<ProviderResult<Title>>, Error> {
        if !self.active(mode)? {
            return Ok(Vec::new());
        }

        let entries = self.client.search(catalog, term).await?;
        let mut results = Vec::with_capacity(entries.len());
        for entry in entries {
            let title = normalize::title(entry)?;
            if let Some(result) = store_for(&self.database, title, Source::List, mode).await? {
                results.push(result);
            }
        }
        Ok(results)
    }

    /// # Errors
    /// Fails for disabled adult browsing, provider errors or catalog errors.
    pub async fn details(
        &self,
        id: Id,
        mode: Mode,
    ) -> Result<Option<ProviderResult<Title>>, Error> {
        if !self.active(mode)? {
            return Ok(None);
        }

        let Some(entry) = self.client.details(id).await? else {
            return Ok(None);
        };
        let title = normalize::title(entry)?;
        Ok(store_for(&self.database, title, Source::Details, mode).await?)
    }
}
