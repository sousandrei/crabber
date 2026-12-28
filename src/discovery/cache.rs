use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicBool, Ordering},
    },
};

use futures_util::future::BoxFuture;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use tokio::sync::Mutex as AsyncMutex;

use super::{
    Error, Source,
    request::{Request, audience},
};
use crate::{
    Database,
    media::{Title, TitleId},
    providers::{Mode, ProviderResult},
};

pub(super) type Fetch =
    dyn Fn(Request) -> BoxFuture<'static, Result<Vec<ProviderResult<Title>>, Error>> + Send + Sync;

#[derive(Debug, Serialize, Deserialize)]
pub(super) enum Hit {
    Stored(TitleId),
    Ambiguous(Box<Title>),
}

pub(super) struct Snapshot {
    pub hits: Vec<Hit>,
    pub fresh: bool,
}

pub(super) struct Cache {
    pub db: Arc<Database>,
    pub adult: Arc<AtomicBool>,
    fetch: Arc<Fetch>,
    locks: Mutex<HashMap<String, Weak<AsyncMutex<()>>>>,
}

impl Cache {
    pub fn new(db: Arc<Database>, fetch: Arc<Fetch>, adult: Arc<AtomicBool>) -> Self {
        Self {
            db,
            adult,
            fetch,
            locks: Mutex::default(),
        }
    }

    pub fn authorize(&self, mode: Mode) -> Result<(), Error> {
        if mode == Mode::Adult && !self.adult.load(Ordering::Relaxed) {
            return Err(Error::AdultDisabled);
        }
        Ok(())
    }

    pub async fn read(&self, req: &Request, scope: &str) -> Result<Option<Snapshot>, Error> {
        let Some((saved, json)) = self.db.discovery_cache(scope).await? else {
            return Ok(None);
        };
        let hits = serde_json::from_str(&json)?;
        let fresh = req.fresh(saved, OffsetDateTime::now_utc().unix_timestamp());
        Ok(Some(Snapshot { hits, fresh }))
    }

    // Only identical requests wait for one another. Drop idle keys on the next miss.
    pub(super) fn lock(&self, scope: &str) -> Arc<AsyncMutex<()>> {
        let mut locks = self.locks.lock().unwrap();
        locks.retain(|_, lock| lock.strong_count() > 0);
        if let Some(lock) = locks.get(scope).and_then(Weak::upgrade) {
            return lock;
        }
        let lock = Arc::new(AsyncMutex::new(()));
        locks.insert(scope.to_owned(), Arc::downgrade(&lock));
        lock
    }

    pub async fn refresh(&self, req: Request, scope: &str) -> Result<Vec<Hit>, Error> {
        let lock = self.lock(scope);
        let _guard = lock.lock().await;
        self.authorize(req.mode)?;
        let allowed = match req.action {
            super::Action::AnimeFeed { .. } => {
                req.mode == Mode::Adult && req.source == Source::AniList
            }
            super::Action::Homepage(_) => req.mode == Mode::General && req.source == Source::Tmdb,
            _ => Source::available(req.mode).contains(&req.source),
        };
        if !allowed {
            return Err(Error::Unavailable);
        }
        if let Some(snapshot) = self.read(&req, scope).await?
            && snapshot.fresh
        {
            return Ok(snapshot.hits);
        }

        let mode = req.mode;
        let source = req.source;
        let started = std::time::Instant::now();
        let results = (self.fetch)(req).await.inspect_err(|_| {
            tracing::warn!(
                ?source,
                elapsed_ms = started.elapsed().as_millis(),
                "metadata provider request failed"
            );
        })?;
        tracing::debug!(
            ?source,
            results = results.len(),
            elapsed_ms = started.elapsed().as_millis(),
            "metadata received"
        );
        self.authorize(mode)?;
        let mut hits = Vec::with_capacity(results.len());
        for result in results {
            match result {
                ProviderResult::Stored(t) if t.audience == audience(mode) => {
                    hits.push(Hit::Stored(t.item.id()));
                }
                ProviderResult::Ambiguous(t) if t.audience == audience(mode) => {
                    hits.push(Hit::Ambiguous(t));
                }
                _ => return Err(Error::Unavailable),
            }
        }

        let payload = serde_json::to_string(&hits)?;
        self.db
            .save_discovery(scope, OffsetDateTime::now_utc().unix_timestamp(), &payload)
            .await?;
        Ok(hits)
    }
}
