//! Choose media within an already matched release. The client owns wire operations.
mod ownership;
mod progress;
pub use progress::{Snapshot, View, Viewer};
mod selection;
pub(crate) use progress::{Download, Progress};
pub(crate) use selection::{match_files, video};
mod settings;
pub use ownership::Manager;
pub(crate) use settings::Settings;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use crate::media::MediaId;
use qbittorrent::{Metadata, Selection};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Episode {
    pub season: u32,
    pub number: u32,
}

pub enum Wanted<'a> {
    Movie(MediaId),
    Episodes(&'a BTreeMap<Episode, MediaId>),
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("confirm all titles in the current managed download")]
    Confirmation,
    #[error("cannot establish exclusive ownership of the output files")]
    UnsafeOutput,
    #[error("cannot verify managed storage")]
    Storage(#[from] std::io::Error),
    #[error("expected one unambiguous movie file")]
    Movie,
    #[error("the requested episode set is empty")]
    Empty,
    #[error("expected one matching file for {0:?}")]
    Coverage(Episode),
    #[error(transparent)]
    Client(#[from] qbittorrent::Error),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error("torrent is already reserved")]
    Reserved,
    #[error("torrent ownership or start is not yet confirmed")]
    Pending,
}

/// One torrent is one removal unit, even when it contains several wanted episodes.
pub struct Plan {
    selection: Selection,
    source_limits: qbittorrent::Seeding,
    folder: &'static str,
    titles: BTreeMap<usize, MediaId>,
}

impl Plan {
    /// # Errors
    /// Rejects missing or ambiguous coverage before any torrent is added.
    pub fn prepare(metadata: Metadata, wanted: &Wanted<'_>) -> Result<Self, Error> {
        let indices = selection::indices(metadata.files(), wanted)?;
        let (folder, titles) = match wanted {
            Wanted::Movie(id) => ("movies", BTreeMap::from([(indices[0], *id)])),
            Wanted::Episodes(episodes) => (
                "shows",
                indices
                    .iter()
                    .copied()
                    .zip(episodes.values().copied())
                    .collect(),
            ),
        };
        Ok(Self {
            selection: metadata.select(&indices)?,
            source_limits: qbittorrent::Seeding::default(),
            folder,
            titles,
        })
    }

    #[must_use]
    pub fn with_source_limits(mut self, limits: qbittorrent::Seeding) -> Self {
        self.source_limits = limits;
        self
    }

    #[must_use]
    pub fn selected_bytes(&self) -> u64 {
        self.selection.selected_bytes()
    }
}
