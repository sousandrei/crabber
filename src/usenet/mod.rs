//! Orchestration for one configured `SABnzbd` instance.
mod progress;
mod reconcile;
mod storage;
#[cfg(test)]
mod tests;

use crate::{
    Database,
    database::nzb::Title,
    media::MediaId,
    scheduler::{Jobs, Scheduler},
    torrents::{View, Wanted},
};
use progress::Feed;
pub(crate) use progress::Viewer;
use sabnzbd::Client;
use serde::Deserialize;
use std::{path::PathBuf, sync::Arc};
use storage::Storage;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Settings {
    #[serde(deserialize_with = "crate::configuration::text")]
    url: String,
    #[serde(deserialize_with = "crate::configuration::text")]
    key: String,
    pub(crate) complete: PathBuf,
    remote: Option<String>,
}

impl Settings {
    pub(crate) async fn validate(self, metrics: &crabber_http::Metrics) -> Result<(), Error> {
        Storage::new(&self)?;
        Client::new(&self.url, self.key, metrics)?.check().await?;
        Ok(())
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Client(#[from] sabnzbd::Error),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error("cannot verify NZB storage")]
    Storage(#[from] std::io::Error),
    #[error("NZB output ownership is uncertain")]
    Unsafe,
    #[error("extracted media does not match the requested titles")]
    Coverage,
    #[error("invalid or already reserved NZB selection")]
    Selection,
    #[error("confirm all titles in the NZB job")]
    Confirmation,
    #[error("NZB job has not settled yet")]
    Pending,
}

#[derive(Clone)]
pub struct Manager {
    db: Arc<Database>,
    client: Client,
    jobs: Jobs,
    acquisitions: Jobs,
    feed: Feed,
    storage: Storage,
    counters: Arc<tokio::sync::Mutex<std::collections::HashMap<String, u64>>>,
}

const KIND: &str = "sabnzbd";

// Persist the label with the UUID so history lookup and cleanup keep using
// the original name even if the catalog title changes after submission.
fn submission_id(title: &str, titles: &[Title]) -> String {
    let mut label = title
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    label.truncate(48);
    let label = label.trim_end_matches('-');
    let label = if label.is_empty() { "Media" } else { label };
    let uuid = uuid::Uuid::now_v7();
    match titles {
        [
            Title {
                season: Some(s),
                episode: Some(e),
                ..
            },
        ] => format!("{label}-S{s:02}E{e:02}-{uuid}"),
        [
            Title {
                season: Some(s), ..
            },
            rest @ ..,
        ] if rest.iter().all(|t| t.season == Some(*s)) => format!("{label}-S{s:02}-{uuid}"),
        _ => format!("{label}-{uuid}"),
    }
}

impl Manager {
    pub(crate) fn folder(&self) -> &std::path::Path {
        self.storage.folder()
    }
    pub(crate) async fn confirm_reason(
        &self,
        job: &crate::database::nzb::Job,
    ) -> Option<&'static str> {
        let name = format!("crabber-{}", job.id);
        let observation = self
            .client
            .observe(job.client_id.as_deref(), &name, None)
            .await;

        let sabnzbd::Observation::History(slot, _) = observation.ok()? else {
            return None;
        };
        match (slot.status.as_str(), job.state.as_str()) {
            ("Failed", "Needs replacement") => Some(
                reconcile::replacement_reason(&slot.fail_message).unwrap_or("Incomplete release"),
            ),
            ("Completed", "Completed") => Some("Quality upgrade"),
            _ => None,
        }
    }

    pub(crate) async fn retire(&self, id: &str) -> sqlx::Result<()> {
        self.jobs
            .schedule(id, time::OffsetDateTime::now_utc(), None)
            .await
    }

    pub(crate) async fn register(
        db: Arc<Database>,
        settings: Option<Settings>,
        metrics: &crabber_http::Metrics,
        scheduler: &mut Scheduler,
    ) -> Result<Option<Self>, Error> {
        let Some(settings) = settings else {
            scheduler.register(KIND, |_| async { Ok(()) });
            return Ok(None);
        };
        let storage = Storage::new(&settings)?;
        let client = Client::new(&settings.url, settings.key, metrics)?;
        let manager = Self {
            db,
            client,
            jobs: scheduler.jobs(KIND),
            acquisitions: scheduler.jobs("acquisition"),
            storage,
            feed: Feed::default(),
            counters: Arc::default(),
        };
        let worker = manager.clone();
        scheduler.register(KIND, move |id| {
            let worker = worker.clone();
            async move {
                if id == "audit" {
                    for key in worker.db.nzb_ids().await? {
                        if worker
                            .db
                            .nzb_job(&key)
                            .await?
                            .is_some_and(|job| job.state == "Completed" && !job.removing)
                        {
                            worker.jobs.enqueue(&key).await?;
                        }
                    }
                } else {
                    worker.refresh(&id).await?;
                }
                Ok(())
            }
        });
        manager
            .jobs
            .ensure_recurring(
                "audit",
                time::OffsetDateTime::now_utc() + time::Duration::DAY,
                std::num::NonZeroU32::new(86400).unwrap(),
            )
            .await?;
        for id in manager.db.nzb_ids().await? {
            let titles = manager.db.nzb_titles(&id).await?;
            manager
                .feed
                .publish(&id, &titles, Some(progress::status("Checking", None)));
            manager.jobs.enqueue(&id).await?;
        }
        Ok(Some(manager))
    }

    /// # Errors
    /// Fails if the server is unreachable or the key lacks queue access.
    pub async fn check(&self) -> Result<(), Error> {
        Ok(self.client.check().await?)
    }

    /// # Errors
    /// Malformed selections, duplicate ownership, storage failure or uncertain submission.
    pub(crate) async fn submit(
        &self,
        title: &str,
        nzb: Vec<u8>,
        wanted: &Wanted<'_>,
        swap: Option<&crate::database::nzb::Swap>,
    ) -> Result<String, Error> {
        let make = |id, season, episode| Title {
            id,
            season,
            episode,
            output: None,
            stamp: None,
        };
        let titles: Vec<_> = match wanted {
            Wanted::Movie(id) => vec![make(*id, None, None)],
            Wanted::Episodes(items) => items
                .iter()
                .map(|(ep, id)| make(*id, Some(ep.season), Some(ep.number)))
                .collect(),
        };
        if titles.is_empty() || nzb.is_empty() {
            return Err(Error::Selection);
        }
        self.check().await?;
        let id = submission_id(title, &titles);
        let reserved = if swap.is_some() {
            self.db.reserve_pack(&id, &titles, swap).await?
        } else {
            self.db.reserve_nzb(&id, &titles).await?
        };
        if !reserved {
            return Err(Error::Selection);
        }
        let result = self.client.submit(&format!("crabber-{id}"), nzb).await;
        match result {
            Ok(remote) => self.db.update_nzb(&id, &remote, "Queued", &[]).await?,
            Err(e @ (sabnzbd::Error::Rejected | sabnzbd::Error::Credentials)) => {
                self.db.finish_nzb(&id).await?;
                return Err(e.into());
            }
            Err(error) => {
                self.jobs.enqueue(&id).await?;
                return Err(error.into());
            }
        }
        self.feed
            .publish(&id, &titles, Some(progress::status("Queued", None)));
        self.jobs.enqueue(&id).await?;
        Ok(id)
    }

    /// # Errors
    /// Returns storage errors while loading the whole job.
    pub async fn removal_preview(&self, id: &str) -> Result<Vec<MediaId>, Error> {
        Ok(self
            .db
            .nzb_titles(id)
            .await?
            .into_iter()
            .map(|t| t.id)
            .collect())
    }

    /// # Errors
    /// Rejects stale, partial or unconfirmed deletions.
    pub async fn remove(&self, id: &str, confirmed: &[MediaId]) -> Result<(), Error> {
        self.queue_removal(id, confirmed, None).await
    }

    pub(crate) async fn queue_removal(
        &self,
        id: &str,
        confirmed: &[MediaId],
        guard: Option<&str>,
    ) -> Result<(), Error> {
        if !self.db.remove_nzb(id, confirmed, guard).await? {
            return Err(Error::Confirmation);
        }
        self.jobs
            .schedule(id, time::OffsetDateTime::now_utc(), None)
            .await?;
        Ok(())
    }

    pub(crate) async fn observe(&self, view: View) -> sqlx::Result<Viewer> {
        let viewer = self.feed.open(view);
        for job in viewer.snapshot().downloads {
            if job.progress.is_none_or(|p| {
                !reconcile::terminal(&p.state)
                    || (p.state == "Completed" && matches!(view, View::Title(_)))
            }) {
                self.jobs
                    .schedule(&job.id, time::OffsetDateTime::now_utc(), None)
                    .await?;
            }
        }
        Ok(viewer)
    }
}
