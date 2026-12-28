use std::sync::Arc;

use tokio::sync::{Mutex, watch};

use super::state::State;
use crate::media::MediaId;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum View {
    Downloads,
    Title(MediaId),
}

#[derive(Clone, PartialEq)]
pub struct Snapshot {
    pub unavailable: bool,
    pub disk_full: bool,
    pub downloads: Vec<Download>,
}

#[derive(Clone, PartialEq)]
pub struct Download {
    pub id: String,
    pub titles: Vec<MediaId>,
    pub progress: Option<Progress>,
}

#[derive(Clone, PartialEq)]
pub struct Progress {
    pub state: String,
    pub fraction: f64,
    pub size: u64,
    pub remaining: u64,
    pub speed: u64,
    pub eta: u64,
    pub needs_replacement: bool,
    pub next_retry_at: Option<i64>,
    pub availability: Option<f64>,
    pub seeds: Option<u32>,
    pub peers: Option<u32>,
    pub replacement_at: Option<i64>,
}

/// Dropping the last handle for a view releases its faster polling interval.
pub struct Viewer {
    view: Arc<View>,
    state: Arc<Mutex<State>>,
    changes: watch::Receiver<()>,
    last: Option<Snapshot>,
}

impl Viewer {
    pub(super) fn new(
        view: Arc<View>,
        state: Arc<Mutex<State>>,
        mut changes: watch::Receiver<()>,
    ) -> Self {
        changes.mark_changed();
        Self {
            view,
            state,
            changes,
            last: None,
        }
    }

    /// Return the current view immediately, then wait for a distinct snapshot.
    pub async fn next_snapshot(&mut self) -> Option<&Snapshot> {
        while self.changes.changed().await.is_ok() {
            let state = self.state.lock().await;
            let snapshot = state.snapshot(*self.view);
            drop(state);

            if self.last.as_ref() != Some(&snapshot) {
                self.last = Some(snapshot);
                return self.last.as_ref();
            }
        }
        None
    }
}

impl State {
    fn snapshot(&self, view: View) -> Snapshot {
        let mut downloads = Vec::new();
        for transfer in self.transfers.values().filter(|t| t.matches(view)) {
            let progress = transfer
                .progress
                .as_ref()
                .filter(|_| !self.unavailable)
                .map(|p| {
                    let (needs_replacement, next_retry_at) = transfer.clock.status(p);
                    Progress {
                        needs_replacement,
                        next_retry_at,
                        availability: p.availability,
                        seeds: p.seeds,
                        peers: p.peers,
                        replacement_at: transfer.clock.replacement_at(p),
                        state: p.torrent.state.clone(),
                        fraction: p.progress,
                        size: p.size,
                        remaining: p.amount_left,
                        speed: p.dlspeed,
                        eta: p.eta,
                    }
                });
            downloads.push(Download {
                id: transfer.job.id.clone(),
                titles: transfer.titles.clone(),
                progress,
            });
        }

        downloads.sort_unstable_by(|a, b| a.id.cmp(&b.id));
        Snapshot {
            unavailable: self.unavailable,
            disk_full: !self.unavailable && self.disk_full,
            downloads,
        }
    }
}
