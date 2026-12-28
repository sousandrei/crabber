use super::Title;
use crate::torrents::{Download, Progress, Snapshot, View};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, Weak},
};
use tokio::sync::watch;

#[derive(Default, Clone)]
pub(super) struct Feed {
    jobs: watch::Sender<BTreeMap<String, Download>>,
    views: Arc<Mutex<Vec<Weak<View>>>>,
}

fn matches(view: View, download: &Download) -> bool {
    match view {
        View::Downloads => true,
        View::Title(id) => download.titles.contains(&id),
    }
}

impl Feed {
    pub fn publish(&self, id: &str, titles: &[Title], progress: Option<Progress>) {
        let item = Download {
            id: id.to_owned(),
            titles: titles.iter().map(|t| t.id).collect(),
            progress,
        };
        self.jobs.send_if_modified(|jobs| {
            if jobs.get(id) == Some(&item) {
                return false;
            }
            jobs.insert(id.to_owned(), item);
            true
        });
    }

    pub fn forget(&self, id: &str) {
        self.jobs.send_if_modified(|jobs| jobs.remove(id).is_some());
    }

    pub fn visible(&self, id: &str) -> bool {
        let jobs = self.jobs.borrow();
        let mut views = self.views.lock().unwrap();
        views.retain(|v| v.strong_count() > 0);
        jobs.get(id).is_some_and(|job| {
            views
                .iter()
                .filter_map(Weak::upgrade)
                .any(|view| matches(*view, job))
        })
    }

    pub fn open(&self, view: View) -> Viewer {
        let view = Arc::new(view);
        let mut views = self.views.lock().unwrap();
        views.retain(|v| v.strong_count() > 0);
        views.push(Arc::downgrade(&view));
        drop(views);
        let mut jobs = self.jobs.subscribe();
        jobs.mark_changed();
        Viewer { view, jobs }
    }
}

pub(crate) struct Viewer {
    view: Arc<View>,
    jobs: watch::Receiver<BTreeMap<String, Download>>,
}

impl Viewer {
    pub fn snapshot(&self) -> Snapshot {
        let downloads: Vec<_> = self
            .jobs
            .borrow()
            .values()
            .filter(|job| matches(*self.view, job))
            .cloned()
            .collect();
        Snapshot {
            unavailable: downloads.iter().any(|d| d.progress.is_none()),
            disk_full: false,
            downloads,
        }
    }

    pub async fn next(&mut self) -> Option<Snapshot> {
        self.jobs.changed().await.ok()?;
        Some(self.snapshot())
    }
}

fn bytes(mb: &str) -> u64 {
    let (whole, part) = mb.split_once('.').unwrap_or((mb, ""));
    let fraction = part.chars().take(6).collect::<String>();
    let scale = 10_u64.pow(u32::try_from(fraction.len()).unwrap_or_default());
    whole
        .parse::<u64>()
        .unwrap_or_default()
        .saturating_mul(1 << 20)
        .saturating_add(fraction.parse::<u64>().unwrap_or_default() * (1 << 20) / scale)
}

pub(super) fn status(state: &str, slot: Option<&sabnzbd::Slot>) -> Progress {
    let size = slot.map_or(0, |s| if s.bytes == 0 { bytes(&s.mb) } else { s.bytes });
    let remaining = slot.map_or(0, |s| bytes(&s.mbleft)).min(size);
    let eta = slot
        .and_then(|s| {
            s.timeleft.split(':').try_fold(0_u64, |acc, n| {
                acc.checked_mul(60)?.checked_add(n.parse().ok()?)
            })
        })
        .unwrap_or_default();
    let fraction = if state == "Completed" {
        1.0
    } else if size > 0 && slot.is_some_and(|s| !s.mbleft.is_empty()) {
        let scaled = u128::from(size - remaining) * 1_000_000 / u128::from(size);
        f64::from(u32::try_from(scaled).unwrap_or_default()) / 1_000_000.0
    } else {
        0.0
    };
    Progress {
        state: state.into(),
        fraction,
        size,
        remaining,
        speed: 0,
        eta,
        needs_replacement: state == "Needs replacement",
        next_retry_at: None,
        availability: None,
        seeds: None,
        peers: None,
        replacement_at: None,
    }
}
