use std::{
    collections::HashMap,
    sync::{Arc, Weak},
};

use qbittorrent::{Changes, Progress};
use time::OffsetDateTime;

use super::View;
use crate::{
    database::torrents::Job,
    media::MediaId,
    torrents::ownership::{TAG, destination},
};

pub(super) struct Transfer {
    pub last_space: Option<(u64, bool)>,
    pub clock: super::clock::Clock,
    pub job: Job,
    pub titles: Vec<MediaId>,
    pub progress: Option<Progress>,
}

impl Transfer {
    fn interval(&self) -> Option<i64> {
        let Some(p) = &self.progress else {
            return Some(30);
        };
        match p.torrent.state.as_str() {
            _ if p.torrent.fetching_metadata() => Some(30),
            "error" | "missingFiles" | "stalledDL" => Some(60),
            "uploading" | "stalledUP" | "queuedUP" | "forcedUP" | "stoppedUP" => None,
            _ if p.amount_left == 0 && p.progress >= 1.0 => None,
            _ => Some(30),
        }
    }

    pub fn matches(&self, view: View) -> bool {
        match view {
            View::Downloads => true,
            View::Title(id) => self.titles.contains(&id),
        }
    }
}

#[derive(Default)]
pub(super) struct State {
    pub transfers: HashMap<String, Transfer>,
    pub rid: u64,
    pub generation: u64,
    pub unavailable: bool,
    pub disk_full: bool,
    pub last: Option<OffsetDateTime>,
    views: Vec<Weak<View>>,
}

impl State {
    pub fn open(&mut self, view: &Arc<View>) -> bool {
        self.views.retain(|v| v.strong_count() > 0);
        let already_visible = self
            .views
            .iter()
            .filter_map(Weak::upgrade)
            .any(|v| v == *view);
        self.views.push(Arc::downgrade(view));

        !self.unavailable
            && !already_visible
            && self
                .transfers
                .values()
                .any(|t| t.matches(**view) && t.interval().is_some())
    }

    pub fn interval(&mut self) -> Option<i64> {
        self.views.retain(|v| v.strong_count() > 0);
        let background = self
            .transfers
            .values()
            .filter_map(Transfer::interval)
            .min()?;
        let mut seconds = background;

        for view in self.views.iter().filter_map(Weak::upgrade) {
            if *view == View::Downloads {
                return Some(1);
            }
            if self
                .transfers
                .values()
                .any(|t| t.matches(*view) && t.interval().is_some())
            {
                seconds = 2;
            }
        }
        Some(seconds)
    }

    pub fn apply(&mut self, changes: &Changes) -> Result<Vec<String>, qbittorrent::Error> {
        let mut repair = Vec::new();
        // Validate the entire batch before advancing the shared cursor.
        let mut updates = Vec::new();
        for (hash, transfer) in &self.transfers {
            if !changes.affects(hash) {
                continue;
            }
            let previous = transfer.progress.as_ref();
            let next = changes
                .resolve(hash, previous)?
                .filter(|p| p.torrent.matches_destination(&destination(&transfer.job)));
            if next.is_none()
                || changes.path_changed(hash)
                || (next
                    .as_ref()
                    .is_some_and(|p| p.torrent.state == "missingFiles")
                    && previous.is_none_or(|p| p.torrent.state != "missingFiles"))
                || (next
                    .as_ref()
                    .is_some_and(|p| p.torrent.state.ends_with("UP"))
                    && previous.is_none_or(|p| !p.torrent.state.ends_with("UP")))
                || (next.as_ref().is_some_and(|p| !p.torrent.has_tag(TAG))
                    && previous.is_none_or(|p| p.torrent.has_tag(TAG)))
            {
                repair.push(hash.clone());
            }
            updates.push((hash.clone(), next));
        }

        for (hash, next) in updates {
            if next.is_none() {
                // A missing client entry says nothing about files on disk.
                self.transfers.remove(&hash);
            } else if let Some(transfer) = self.transfers.get_mut(&hash) {
                transfer.progress = next;
            }
        }
        self.rid = changes.rid;
        self.disk_full = changes.disk_full(self.disk_full);
        Ok(repair)
    }
}
