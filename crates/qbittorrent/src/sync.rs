use std::collections::{HashMap, HashSet};

use serde::Deserialize;

use crate::{Client, Error, Torrent};

#[derive(Clone, Debug, PartialEq)]
pub struct Progress {
    pub torrent: Torrent,
    pub progress: f64,
    pub size: u64,
    pub amount_left: u64,
    pub dlspeed: u64,
    pub eta: u64,
    pub availability: Option<f64>,
    pub seeds: Option<u32>,
    pub peers: Option<u32>,
}

#[derive(Deserialize)]
pub struct Changes {
    pub rid: u64,
    #[serde(default)]
    full_update: bool,
    #[serde(default)]
    torrents: HashMap<String, Patch>,
    #[serde(default)]
    torrents_removed: HashSet<String>,
    #[serde(default)]
    server_state: ServerState,
}

#[derive(Default, Deserialize)]
struct ServerState {
    free_space_on_disk: Option<i64>,
}

#[derive(Deserialize)]
struct Patch {
    name: Option<String>,
    content_path: Option<String>,
    state: Option<String>,
    save_path: Option<String>,
    download_path: Option<String>,
    auto_tmm: Option<bool>,
    tags: Option<String>,
    progress: Option<f64>,
    size: Option<u64>,
    amount_left: Option<u64>,
    dlspeed: Option<u64>,
    eta: Option<u64>,
    availability: Option<f64>,
    num_seeds: Option<u32>,
    num_leechs: Option<u32>,
}

impl Client {
    /// Start with zero and reuse the last successfully applied response ID.
    ///
    /// # Errors
    /// Reports transport errors and malformed or incomplete initial responses.
    pub async fn sync(&self, rid: u64) -> Result<Changes, Error> {
        let bytes = self
            .query("api/v2/sync/maindata", &[("rid", rid)], 32 * 1024 * 1024)
            .await?;
        let changes: Changes =
            serde_json::from_slice(&bytes).map_err(|_| Error::InvalidResponse)?;

        if rid == 0 && !changes.full_update {
            return Err(Error::InvalidResponse);
        }
        Ok(changes)
    }
}

impl Changes {
    #[must_use]
    pub fn path_changed(&self, hash: &str) -> bool {
        self.torrents
            .get(hash)
            .is_some_and(|p| p.name.is_some() || p.content_path.is_some())
    }

    /// qBittorrent reports space for its default path, which can differ from a job's path.
    #[must_use]
    pub fn disk_full(&self, previous: bool) -> bool {
        self.server_state
            .free_space_on_disk
            .map_or(!self.full_update && previous, |bytes| bytes == 0)
    }

    /// Full updates also invalidate hashes omitted from the new baseline.
    #[must_use]
    pub fn affects(&self, hash: &str) -> bool {
        self.full_update || self.torrents.contains_key(hash) || self.torrents_removed.contains(hash)
    }

    /// Resolve a single tracked hash, discarding the old baseline on a server reset.
    ///
    /// # Errors
    /// Rejects incomplete baselines and invalid progress values.
    pub fn resolve(
        &self,
        hash: &str,
        previous: Option<&Progress>,
    ) -> Result<Option<Progress>, Error> {
        if self.torrents_removed.contains(hash) {
            return Ok(None);
        }
        let old = previous.filter(|p| !self.full_update && p.torrent.hash == hash);
        let Some(patch) = self.torrents.get(hash) else {
            return Ok(old.cloned());
        };

        let progress = field(patch.progress.as_ref(), old.map(|p| &p.progress))?;
        if !(0.0..=1.0).contains(&progress) {
            return Err(Error::InvalidResponse);
        }

        let torrent = old.map(|p| &p.torrent);
        Ok(Some(Progress {
            torrent: Torrent {
                hash: hash.to_owned(),
                state: field(patch.state.as_ref(), torrent.map(|p| &p.state))?,
                save_path: field(patch.save_path.as_ref(), torrent.map(|p| &p.save_path))?,
                download_path: field(
                    patch.download_path.as_ref(),
                    torrent.map(|p| &p.download_path),
                )?,
                auto_tmm: field(patch.auto_tmm.as_ref(), torrent.map(|p| &p.auto_tmm))?,
                tags: patch
                    .tags
                    .as_ref()
                    .or_else(|| torrent.map(|t| &t.tags))
                    .cloned()
                    .unwrap_or_default(),
            },
            progress,
            availability: patch
                .availability
                .or_else(|| old?.availability)
                .filter(|v| *v >= 0.0),
            seeds: patch.num_seeds.or_else(|| old?.seeds),
            peers: patch.num_leechs.or_else(|| old?.peers),
            size: field(patch.size.as_ref(), old.map(|p| &p.size))?,
            amount_left: field(patch.amount_left.as_ref(), old.map(|p| &p.amount_left))?,
            dlspeed: field(patch.dlspeed.as_ref(), old.map(|p| &p.dlspeed))?,
            eta: field(patch.eta.as_ref(), old.map(|p| &p.eta))?,
        }))
    }
}

fn field<T: Clone>(change: Option<&T>, previous: Option<&T>) -> Result<T, Error> {
    change.or(previous).cloned().ok_or(Error::InvalidResponse)
}
