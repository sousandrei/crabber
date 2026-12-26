mod state;
mod viewer;
pub use viewer::{Snapshot, View, Viewer};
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
    state: Arc<Mutex<State>>,
    jobs: Jobs,
    changes: watch::Sender<()>,
}

impl Tracker {
    pub fn register(scheduler: &mut Scheduler, client: Option<Client>, ownership: Jobs) -> Self {
        let tracker = Self {
            state: Arc::default(),
            jobs: scheduler.jobs(KIND),
            changes: watch::channel(()).0,
        };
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

    pub async fn track(&self, db: &Database, job: Job, startup: bool) -> sqlx::Result<()> {
        if job.stage != Stage::Managed {
            return Ok(());
        }
        let titles = db
            .torrent_files(&job.id)
            .await?
            .into_iter()
            .filter_map(|file| file.title)
            .collect();
        let mut state = self.state.lock().await;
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
                state.unavailable = true;
                self.changes.send_replace(());
                state.rid = 0;
                state.last = None;
                return Err(error.into());
            }
        };
        state.unavailable = false;
        self.changes.send_replace(());
        let now = OffsetDateTime::now_utc();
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
