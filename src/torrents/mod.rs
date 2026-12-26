//! Choose media within an already matched release. The client owns wire operations.
mod selection;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use qbittorrent::{Client, Destination, Metadata, Selection, Stopped};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Episode {
    pub season: u32,
    pub number: u32,
}

pub enum Wanted<'a> {
    Movie,
    Episodes(&'a BTreeSet<Episode>),
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("expected one unambiguous movie file")]
    Movie,
    #[error("the requested episode set is empty")]
    Empty,
    #[error("expected one matching file for {0:?}")]
    Coverage(Episode),
    #[error(transparent)]
    Client(#[from] qbittorrent::Error),
}

/// One torrent is one removal unit, even when it contains several wanted episodes.
pub struct Plan {
    selection: Selection,
    folder: &'static str,
}

impl Plan {
    /// # Errors
    /// Rejects missing or ambiguous coverage before any torrent is added.
    pub fn prepare(metadata: Metadata, wanted: &Wanted<'_>) -> Result<Self, Error> {
        let indices = selection::indices(metadata.files(), wanted)?;
        let folder = match wanted {
            Wanted::Movie => "movies",
            Wanted::Episodes(_) => "shows",
        };
        Ok(Self {
            selection: metadata.select(&indices)?,
            folder,
        })
    }

    #[must_use]
    pub fn selected_bytes(&self) -> u64 {
        self.selection.selected_bytes()
    }

    /// Supply the configured media root as seen by qBittorrent.
    ///
    /// # Errors
    /// Returns client validation, duplicate or submission errors.
    pub async fn submit(self, client: &Client, media_root: &str) -> Result<Stopped, Error> {
        let root = media_root.trim_end_matches(['/', '\\']);
        if media_root.trim().is_empty() {
            return Err(qbittorrent::Error::InvalidDestination.into());
        }
        let paths = Destination {
            incomplete: &format!("{root}/incomplete"),
            completed: &format!("{root}/{}", self.folder),
        };
        Ok(client.submit_stopped(self.selection, paths).await?)
    }
}
