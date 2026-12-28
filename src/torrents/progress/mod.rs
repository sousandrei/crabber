mod clock;
mod recovery;
mod state;
mod viewer;
pub use viewer::{Download, Progress, Snapshot, View, Viewer};
#[cfg(test)]
mod tests;

use std::sync::Arc;

use qbittorrent::Client;
use time::{Duration, OffsetDateTime};
use tokio::sync::{Mutex, watch};

use super::Error;
use crate::{
    Database,
    database::torrents::{Job, Stage},
    scheduler::{Jobs, Scheduler},
};
use state::{State, Transfer};

const KIND: &str = "torrent_progress";

#[derive(Clone)]
pub(super) struct Tracker {
    db: Arc<Database>,
    recovery: Jobs,
    acquisitions: Jobs,
    state: Arc<Mutex<State>>,
    jobs: Jobs,
    changes: watch::Sender<()>,
}

impl Tracker {
    pub async fn stalled_remaining(&self, hash: &str) -> Option<u64> {
        let state = self.state.lock().await;
        let p = state.transfers.get(hash)?.progress.as_ref()?;
        (!state.unavailable
            && !state.disk_full
            && p.torrent.state == "stalledDL"
            && p.amount_left > 0)
            .then_some(p.amount_left)
    }

    pub async fn selection_status(&self, hash: &str) -> Option<(bool, u64)> {
        let state = self.state.lock().await;
        if state.unavailable || state.disk_full {
            return None;
        }
        let transfer = state.transfers.get(hash)?;
        let p = transfer.progress.as_ref()?;
        let completed = p.torrent.state.ends_with("UP");
        (completed || transfer.clock.status(p).0).then_some((completed, p.amount_left))
    }

    pub async fn completed(&self, view: View) -> Vec<String> {
        self.state
            .lock()
            .await
            .transfers
            .values()
            .filter(|t| {
                t.matches(view)
                    && t.progress
                        .as_ref()
                        .is_some_and(|p| p.torrent.state.ends_with("UP"))
            })
            .map(|t| t.job.hash.clone())
            .collect()
    }

    pub async fn forget(&self, hash: &str, id: &str) {
        let mut state = self.state.lock().await;
        if state.transfers.get(hash).is_some_and(|t| t.job.id == id) {
            state.transfers.remove(hash);
            self.changes.send_replace(());
        }
    }

    pub fn register(
        db: Arc<Database>,
        scheduler: &mut Scheduler,
        client: Option<Client>,
        ownership: Jobs,
    ) -> Self {
        let tracker = Self {
            db,
            recovery: scheduler.jobs(recovery::KIND),
            acquisitions: scheduler.jobs("acquisition"),
            state: Arc::default(),
            jobs: scheduler.jobs(KIND),
            changes: watch::channel(()).0,
        };
        tracker.register_recovery(scheduler, client.clone());
        let worker = tracker.clone();
        scheduler.register(KIND, move |_| {
            let tracker = worker.clone();
            let client = client.clone();
            let ownership = ownership.clone();

            async move {
                if let Some(client) = client {
                    tracker.refresh(&client, &ownership).await?;
                }
                Ok(())
            }
        });
        tracker
    }

    pub async fn track(&self, job: Job, startup: bool) -> sqlx::Result<()> {
        if job.stage != Stage::Managed {
            return Ok(());
        }
        let clock = clock::Clock::restore(self.db.torrent_checkpoint(&job.id).await?);
        let titles = self
            .db
            .torrent_files(&job.id)
            .await?
            .into_iter()
            .filter_map(|file| file.title)
            .collect();
        let mut state = self.state.lock().await;
        if self.db.removal_pending(&job.id).await? {
            return Ok(());
        }
        if state
            .transfers
            .get(&job.hash)
            .is_some_and(|t| t.job.id == job.id)
        {
            return Ok(());
        }

        if !startup && !state.unavailable {
            self.jobs
                .schedule("", OffsetDateTime::now_utc(), None)
                .await?;
        } else if state.transfers.is_empty() {
            self.jobs.enqueue("").await?;
        }
        state.transfers.insert(
            job.hash.clone(),
            Transfer {
                last_space: None,
                clock,
                job,
                titles,
                progress: None,
            },
        );
        // The new hash could already exist in qBittorrent's last response.
        state.rid = 0;
        state.generation += 1;
        self.changes.send_replace(());
        state.last = None;
        Ok(())
    }

    pub async fn open(&self, view: View) -> sqlx::Result<Viewer> {
        let view = Arc::new(view);
        let mut state = self.state.lock().await;
        if state.open(&view) {
            self.jobs
                .schedule("", OffsetDateTime::now_utc(), None)
                .await?;
            state.last = None;
        }
        Ok(Viewer::new(
            view,
            self.state.clone(),
            self.changes.subscribe(),
        ))
    }

    async fn refresh(&self, client: &Client, ownership: &Jobs) -> Result<(), Error> {
        let mut state = self.state.lock().await;
        let Some(seconds) = state.interval() else {
            return Ok(());
        };
        // A viewer may have closed since the scheduler saved this deadline.
        if let Some(last) = state.last {
            let due = last + Duration::seconds(seconds);
            if due.unix_timestamp() > OffsetDateTime::now_utc().unix_timestamp() {
                self.jobs.schedule("", due, None).await?;
                return Ok(());
            }
        }

        let rid = state.rid;
        let generation = state.generation;
        drop(state);
        let response = client.sync(rid).await;
        let mut state = self.state.lock().await;
        if generation != state.generation {
            // A transfer added during a retry shares this job's revision.
            // Preserve the retry on failure or request a fresh baseline on success.
            response?;
            self.jobs
                .schedule("", OffsetDateTime::now_utc(), None)
                .await?;
            return Ok(());
        }

        let repairs = match response.and_then(|changes| state.apply(&changes)) {
            Ok(repairs) => repairs,
            Err(error) => {
                if !state.unavailable {
                    tracing::warn!("qBittorrent progress unavailable");
                }
                state.unavailable = true;
                for transfer in state.transfers.values_mut() {
                    transfer.clock.suspend();
                }
                self.changes.send_replace(());
                state.rid = 0;
                state.last = None;
                return Err(error.into());
            }
        };
        if state.unavailable {
            tracing::info!("qBittorrent progress restored");
        }
        state.unavailable = false;
        let now = OffsetDateTime::now_utc();
        self.observe_progress(&mut state, now.unix_timestamp())
            .await?;
        self.changes.send_replace(());
        state.last = Some(now);

        for hash in repairs {
            ownership.enqueue(&hash).await?;
        }
        if let Some(seconds) = state.interval() {
            self.jobs
                .schedule("", now + Duration::seconds(seconds), None)
                .await?;
        }
        Ok(())
    }
}
