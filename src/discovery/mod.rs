//! Cached discovery over the configured metadata providers.
pub mod artwork;
mod cache;
mod collections;
mod details;
mod error;
mod homepage;
pub(crate) use homepage::Row;
mod page;
mod request;
mod sources;
pub(crate) use sources::Extras;
#[cfg(test)]
mod tests;

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use crate::{
    Database,
    providers::Mode,
    scheduler::{Jobs, Scheduler},
};
use cache::{Cache, Fetch};
pub use collections::Member;
pub use error::Error;
pub use page::Page;
pub use request::Source;
use request::{Action, Request};

#[derive(Clone)]
pub struct Discovery {
    cache: Arc<Cache>,
    sources: Option<Arc<sources::Sources>>,
    jobs: Jobs,
    tmdb_enabled: bool,
    pub artwork: artwork::Artwork,
}

impl Discovery {
    pub(crate) fn register(
        db: Arc<Database>,
        scheduler: &mut Scheduler,
        metrics: &crabber_http::Metrics,
        key: Option<tmdb::ApiKey>,
    ) -> anyhow::Result<Self> {
        let adult = Arc::default();
        let tmdb_enabled = key.is_some();
        let sources = Arc::new(sources::Sources::new(db.clone(), metrics, &adult, key)?);
        let shared = sources.clone();
        let fetch: Arc<Fetch> = Arc::new(move |request| {
            let sources = sources.clone();
            Box::pin(async move { sources.fetch(request).await })
        });

        let mut service = Self::with_fetch(db, scheduler, fetch, adult, metrics, tmdb_enabled)?;
        service.sources = Some(shared);
        Ok(service)
    }

    fn with_fetch(
        db: Arc<Database>,
        scheduler: &mut Scheduler,
        fetch: Arc<Fetch>,
        adult: Arc<AtomicBool>,
        metrics: &crabber_http::Metrics,
        tmdb_enabled: bool,
    ) -> anyhow::Result<Self> {
        let cache = Arc::new(Cache::new(db, fetch, adult));
        let artwork = artwork::Artwork::register(cache.clone(), scheduler, metrics)?;
        let worker = cache.clone();
        let jobs = scheduler.register("discovery_refresh", move |scope| {
            let worker = worker.clone();
            async move {
                let request = serde_json::from_str(&scope)?;
                match worker.refresh(request, &scope).await {
                    Ok(_) | Err(Error::AdultDisabled | Error::Unavailable) => Ok(()),
                    Err(error) => Err(error.into()),
                }
            }
        });
        let service = Self {
            cache,
            sources: None,
            jobs,
            tmdb_enabled,
            artwork,
        };
        let worker = service.clone();
        scheduler.register("series_refresh", move |scope| {
            let worker = worker.clone();
            async move {
                worker.refresh_series(&scope).await?;
                Ok(())
            }
        });
        Ok(service)
    }

    pub(crate) fn adult_enabled(&self) -> bool {
        self.cache.adult.load(Ordering::Relaxed)
    }

    /// Apply the administrator's global setting to foreground and queued work.
    pub fn set_adult_enabled(&self, enabled: bool) {
        self.cache.adult.store(enabled, Ordering::Relaxed);
    }

    /// # Errors
    /// Fails for disabled modes or persistence errors. Provider outages are reported on the page.
    pub async fn search(&self, term: &str, mode: Mode) -> Result<Page, Error> {
        self.cache.authorize(mode)?;
        let term = term.trim();
        if term.is_empty() {
            return Ok(Page::default());
        }

        let requests = Source::available(mode)
            .iter()
            .map(|&source| Request {
                mode,
                source,
                action: Action::Search(term.to_owned()),
            })
            .collect();
        self.load(mode, requests).await
    }

    /// # Errors
    /// Returns catalog and scheduling errors for the hosted trending movie feed.
    pub async fn trending_movies(&self, mode: Mode) -> Result<Page, Error> {
        self.cache.authorize(mode)?;
        if mode != Mode::General {
            return Err(Error::Unavailable);
        }
        self.load(
            mode,
            vec![Request {
                mode,
                source: Source::Radarr,
                action: Action::Trending,
            }],
        )
        .await
    }
}
