//! Durable, single-owner requests. Only the scheduler submits a matched download.
mod collections;
mod dispatch;
mod plan;
use crate::database::acquisition::SelectionChange;
pub(crate) use plan::Preferences;
mod playback;
mod rank;
mod retention;
mod season;
#[cfg(test)]
pub(crate) mod tests;
use crate::{
    Database,
    indexers::{self, Indexers},
    media::MediaId,
    scheduler::{Jobs, Scheduler},
    torrents::{self, Episode, Wanted},
    usenet,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};
use time::OffsetDateTime;
use znab::{Protocol, Query};

#[derive(Default, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Clone, Copy, Debug)]
pub enum Quality {
    Hd,
    #[default]
    FullHd,
    Uhd,
    Max,
}

#[derive(Default, Serialize, Deserialize, PartialEq, Eq, Clone, Copy)]
pub enum Availability {
    Strict,
    #[default]
    AcceptLower,
    Upgrade,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Request {
    pub query: Query,
    /// One movie or the exact episode numbers covered by the request.
    pub titles: Vec<(MediaId, Option<u32>)>,
    pub language: Option<String>,
    pub preferred: Option<Protocol>,
    #[serde(default)]
    pub(crate) allow_pack: bool,
    pub quality: Quality,
    pub availability: Availability,
}

impl Request {
    fn episodes(&self) -> BTreeMap<Episode, MediaId> {
        self.titles
            .iter()
            .filter_map(|(id, number)| {
                Some((
                    Episode {
                        season: self.query.season?,
                        number: (*number)?,
                    },
                    *id,
                ))
            })
            .collect()
    }
    fn valid(&self) -> bool {
        if self.query.title.trim().is_empty() || self.titles.is_empty() {
            return false;
        }
        if self.query.season.is_none() {
            self.query.episode.is_none() && self.titles.len() == 1 && self.titles[0].1.is_none()
        } else {
            self.episodes().len() == self.titles.len()
                && self
                    .query
                    .episode
                    .is_none_or(|ep| self.titles.len() == 1 && self.titles[0].1 == Some(ep))
        }
    }
}

#[derive(Default, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Progress {
    pub quality: Option<Quality>,
    pub episodes: BTreeMap<u32, String>,
    pub shortage: Option<(u64, u64)>,
    pub incomplete_search: bool,
    pub unavailable_matches: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    choice: Option<Choice>,
    current: Option<String>,
    failed: Vec<String>,
    // Indexed by position in failed. Older acquisitions have no recorded reasons.
    replacement_reasons: BTreeMap<usize, String>,
    target_only: bool,
    retries: u8,
}

// No indexer links or credentials in persisted progress.
#[derive(Clone, Serialize, Deserialize)]
struct Choice {
    key: String,
    transfer: Option<String>,
    remaining: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Catalog(#[from] crate::CatalogError),
    #[error("invalid or duplicate request")]
    Invalid,
    #[error("no compatible download client or media path")]
    Client,
    #[error("download submission requires reconciliation")]
    Pending,
    #[error("cannot read free space")]
    Storage,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error(transparent)]
    Indexers(#[from] indexers::Error),
    #[error("invalid acquisition state")]
    State(#[from] serde_json::Error),
}

pub struct Manager {
    db: Arc<Database>,
    pub indexers: Arc<Indexers>,
    jobs: Jobs,
    expiry: Jobs,
    pub(crate) torrents: Option<torrents::Manager>,
    pub(crate) usenet: Option<usenet::Manager>,
    media: Option<String>,
    codecs: Vec<String>,
    audio: Vec<String>,
    busy: std::sync::Mutex<std::collections::BTreeSet<String>>,
    dispatch: tokio::sync::Mutex<()>,
}

impl Manager {
    pub(crate) async fn register(
        db: Arc<Database>,
        mut settings: indexers::Settings,
        metrics: &crabber_http::Metrics,
        scheduler: &mut Scheduler,
        torrents: Option<torrents::Manager>,
        usenet: Option<usenet::Manager>,
    ) -> Result<Arc<Self>, Error> {
        let media = settings.media.take();
        if media
            .as_deref()
            .is_some_and(|p| !std::path::Path::new(p).is_absolute())
        {
            return Err(Error::Client);
        }
        let codecs = std::mem::take(&mut settings.codecs);
        let audio = std::mem::take(&mut settings.audio);
        let indexers = Indexers::register(db.clone(), settings, metrics, scheduler).await?;
        let manager = Arc::new(Self {
            db,
            indexers,
            torrents,
            usenet,
            media,
            codecs,
            audio,
            jobs: scheduler.jobs("acquisition"),
            expiry: scheduler.jobs("retention"),
            busy: std::sync::Mutex::default(),
            dispatch: tokio::sync::Mutex::new(()),
        });
        let worker = manager.clone();
        scheduler.register("acquisition", move |id| {
            let worker = worker.clone();
            async move {
                worker.reconcile(&id).await?;
                Ok(())
            }
        });
        let additions = manager.clone();
        scheduler.register("episode_added", move |scope| {
            let additions = additions.clone();
            async move {
                additions.add_episode(&scope).await?;
                Ok(())
            }
        });
        let cleanup = manager.clone();
        scheduler.register("retention", move |job| {
            let cleanup = cleanup.clone();
            async move { cleanup.expire(&job).await }
        });
        let records = manager.db.clone();
        let sweep = scheduler.register("retention_repair", move |_| {
            let records = records.clone();
            async move {
                records.repair_retention().await?;
                Ok(())
            }
        });
        sweep
            .ensure_recurring(
                "",
                OffsetDateTime::now_utc() + time::Duration::DAY,
                const { std::num::NonZeroU32::new(86400).unwrap() },
            )
            .await?;

        manager.db.repair_reservations().await?;
        for id in manager.db.requests().await? {
            manager.jobs.enqueue(&id).await?;
        }
        Ok(manager)
    }

    /// # Errors
    /// Invalid coverage, duplicate selection or scheduling failure.
    pub async fn request(&self, request: &Request) -> Result<String, Error> {
        self.request_batch(std::slice::from_ref(request), None, SelectionChange::Units)
            .await?
            .pop()
            .ok_or(Error::Invalid)
    }

    async fn request_batch(
        &self,
        requests: &[Request],
        user: Option<&str>,
        change: SelectionChange<'_>,
    ) -> Result<Vec<String>, Error> {
        if requests.iter().any(|r| !r.valid()) {
            return Err(Error::Invalid);
        }
        if self.protocols().is_empty() {
            return Err(Error::Client);
        }
        let mut entries = Vec::new();
        for request in requests {
            entries.push(crate::database::acquisition::Pending {
                id: uuid::Uuid::now_v7().to_string(),
                spec: serde_json::to_string(request)?,
                titles: request.titles.iter().map(|t| t.0).collect(),
            });
        }
        if !self.db.select_media(&entries, user, change).await? {
            return Err(Error::Invalid);
        }
        // Restart recovery requeues committed intent even if scheduling is interrupted.
        for entry in &entries {
            self.jobs.enqueue(&entry.id).await?;
        }
        Ok(entries.into_iter().map(|entry| entry.id).collect())
    }

    /// Cancel only pending searches. Managed transfers use their whole-job confirmation flow.
    /// # Errors
    /// Storage failure while cancelling.
    pub async fn cancel(&self, id: &str) -> Result<bool, Error> {
        let _guard = self.dispatch.lock().await;
        let mut cancelled = false;
        if let Some(state) = self.status(id).await? {
            for child in state.episodes.values() {
                if self.db.cancel_request(child).await? {
                    self.jobs.cancel(child).await?;
                    cancelled = true;
                }
            }
            if !state.episodes.is_empty() {
                self.prune_group(id, state).await?;
                return Ok(cancelled);
            }
        }
        cancelled = self.db.cancel_request(id).await?;
        if cancelled {
            self.jobs.cancel(id).await?;
        }
        Ok(cancelled)
    }

    /// # Errors
    /// Database or decoding failure.
    pub async fn status(&self, id: &str) -> Result<Option<Progress>, Error> {
        let Some(row) = self.db.acquisition(id).await? else {
            return Ok(None);
        };
        let state = serde_json::from_str(&row.progress)?;
        if row.count > 0 {
            return Ok(Some(state));
        }
        self.group_status(state).await
    }

    async fn waiting(&self, media: MediaId, id: &str) -> Result<bool, Error> {
        let now = OffsetDateTime::now_utc();
        let rows = self.db.activity_for(Some(&media.to_string()), None).await?;
        Ok(rows.iter().any(|row| {
            row.acquisition_id == id
                && !row.submitted
                && row.jellyfin_item.is_none()
                && row.completed_at.is_none()
                && row.next_attempt.is_some_and(|at| at > now.unix_timestamp())
        }))
    }

    pub(crate) async fn retry_search_now(&self, media: MediaId, id: &str) -> Result<bool, Error> {
        let _guard = self.dispatch.lock().await;
        let now = OffsetDateTime::now_utc();
        if !self.waiting(media, id).await?
            || self.db.has_unaired(id).await?
            || self.db.current_transfer(id).await?.is_some()
        {
            return Ok(false);
        }

        let Some(record) = self.db.acquisition(id).await? else {
            return Ok(false);
        };
        let request: Request = serde_json::from_str(&record.request)?;
        self.indexers.refresh_query(request.query).await;
        self.jobs.schedule(id, now, None).await?;
        Ok(true)
    }

    fn protocols(&self) -> Vec<Protocol> {
        let mut protocols = vec![];
        if self.torrents.is_some() && self.media.is_some() {
            protocols.push(Protocol::Torrent);
        }
        if self.usenet.is_some() {
            protocols.push(Protocol::Usenet);
        }
        protocols
    }

    async fn later(&self, id: &str, seconds: i64) -> Result<(), Error> {
        self.jobs
            .schedule(
                id,
                OffsetDateTime::now_utc() + time::Duration::seconds(seconds),
                None,
            )
            .await?;
        Ok(())
    }
}
