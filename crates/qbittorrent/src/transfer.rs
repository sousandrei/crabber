use serde::Deserialize;

use super::{Client, Error, Metadata};

#[derive(Clone, Copy)]
pub struct Destination<'a> {
    pub incomplete: &'a str,
    pub completed: &'a str,
}

pub struct Selection {
    metadata: Metadata,
    wanted: Vec<bool>,
    bytes: u64,
}

impl Metadata {
    /// Select indices from the inspected file list. Unselected files get priority zero.
    ///
    /// # Errors
    /// Rejects empty, duplicate or unknown indices and zero-byte selections.
    pub fn select(self, indices: &[usize]) -> Result<Selection, Error> {
        let mut wanted = vec![false; self.files().len()];
        let mut bytes = 0;
        for &index in indices {
            let selected = wanted.get_mut(index).ok_or(Error::InvalidSelection)?;
            if *selected {
                return Err(Error::InvalidSelection);
            }
            *selected = true;
            // Metadata validation already checked the sum of all file lengths.
            bytes += self.files()[index].length;
        }
        if bytes == 0 {
            return Err(Error::InvalidSelection);
        }

        Ok(Selection {
            metadata: self,
            wanted,
            bytes,
        })
    }
}

impl Selection {
    #[must_use]
    pub fn metadata(&self) -> &Metadata {
        &self.metadata
    }

    #[must_use]
    pub fn selected_bytes(&self) -> u64 {
        self.bytes
    }
}

#[derive(Deserialize)]
struct AddResponse {
    added_torrent_ids: Vec<String>,
    success_count: u32,
    failure_count: u32,
    pending_count: u32,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Torrent {
    pub hash: String,
    pub state: String,
    #[serde(default)]
    pub(crate) tags: String,
    pub(crate) save_path: String,
    pub(crate) download_path: String,
    pub(crate) auto_tmm: bool,
}

impl Torrent {
    #[must_use]
    pub fn matches_destination(&self, destination: &Destination<'_>) -> bool {
        !self.auto_tmm
            && same_path(&self.save_path, destination.completed)
            && same_path(&self.download_path, destination.incomplete)
    }
}

#[derive(Deserialize)]
pub(super) struct Entry {
    pub(super) index: usize,
    pub(super) name: String,
    pub(super) size: u64,
    priority: u8,
}

/// Only a confirmed submission can produce a handle for starting a transfer.
pub struct Stopped {
    client: Client,
    selection: Selection,
    completed: String,
    incomplete: String,
}

#[must_use]
pub enum Start {
    /// qBittorrent is checking existing data. Recheck this handle without resubmitting.
    Checking(Stopped),
    Started,
}

impl Client {
    /// Ask qBittorrent to verify the restored data without overriding pause or seeding policy.
    ///
    /// # Errors
    /// Rejects bulk selectors and unconfirmed responses.
    pub async fn recheck(&self, hash: &str) -> Result<(), Error> {
        if hash.len() != 40 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::InvalidSource);
        }
        let headers = self.auth.headers(&self.http, None).await?;
        let reply = self
            .http
            .post_form("api/v2/torrents/recheck", &[("hashes", hash)], headers, 128)
            .await?;
        if !reply.body.is_empty() && reply.body != b"Ok." {
            return Err(Error::Unconfirmed);
        }
        Ok(())
    }

    pub(super) async fn file_entries(&self, hash: &str) -> Result<Vec<Entry>, Error> {
        if hash.len() != 40 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::InvalidSource);
        }
        let body = self
            .query("api/v2/torrents/files", &[("hash", hash)], 16 * 1024 * 1024)
            .await?;
        serde_json::from_slice(&body).map_err(|_| Error::InvalidResponse)
    }

    /// # Errors
    /// Rejects invalid hashes and unexpected or unsuccessful responses.
    pub async fn lookup(&self, hash: &str) -> Result<Option<Torrent>, Error> {
        let torrent = self.lookup_one::<Torrent>(hash).await?;
        if torrent.as_ref().is_some_and(|t| t.hash != hash) {
            return Err(Error::InvalidResponse);
        }
        Ok(torrent)
    }

    pub(super) async fn lookup_one<T: serde::de::DeserializeOwned>(
        &self,
        hash: &str,
    ) -> Result<Option<T>, Error> {
        if hash.len() != 40 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::InvalidSource);
        }
        let body = self
            .query("api/v2/torrents/info", &[("hashes", hash)], 1024 * 1024)
            .await?;
        let mut list: Vec<T> = serde_json::from_slice(&body).map_err(|_| Error::InvalidResponse)?;
        match list.as_slice() {
            [] => Ok(None),
            [_] => Ok(list.pop()),
            _ => Err(Error::InvalidResponse),
        }
    }

    /// Add from qBittorrent's metadata cache. Never fall back to an unfiltered add.
    ///
    /// # Errors
    /// Fails for duplicates, missing cached metadata, uncertain submissions or HTTP errors.
    pub async fn submit_stopped(
        &self,
        selection: Selection,
        destination: Destination<'_>,
    ) -> Result<Stopped, Error> {
        let hash = selection.metadata.hash();
        if !valid_path(destination.completed)
            || !valid_path(destination.incomplete)
            || same_path(destination.completed, destination.incomplete)
        {
            return Err(Error::InvalidDestination);
        }
        if self.lookup(hash).await?.is_some() {
            return Err(Error::AlreadyPresent);
        }

        let priorities = selection
            .wanted
            .iter()
            .map(|&wanted| if wanted { "1" } else { "0" })
            .collect::<Vec<_>>()
            .join(",");
        let limits = self.seeding.fields();
        let mut fields = vec![
            ("urls", hash),
            ("filePriorities", &priorities),
            ("stopped", "true"),
            ("stopCondition", "None"),
            ("autoTMM", "false"),
            ("savepath", destination.completed),
            ("useDownloadPath", "true"),
            ("downloadPath", destination.incomplete),
        ];
        for (field, value) in &limits {
            if let Some(value) = value {
                fields.push((*field, value.as_str()));
            }
        }

        let headers = self.auth.headers(&self.http, None).await?;
        let reply = self
            .http
            .post_form("api/v2/torrents/add", &fields, headers, 4096)
            .await?;
        let added: AddResponse =
            serde_json::from_slice(&reply.body).map_err(|_| Error::Unconfirmed)?;
        if reply.status != 200
            || added.success_count != 1
            || added.failure_count != 0
            || added.pending_count != 0
            || added.added_torrent_ids != [hash]
        {
            return Err(Error::Unconfirmed);
        }

        Ok(self.restore_stopped(selection, destination))
    }

    /// Rebuild a previously submitted handle. Starting still requires live verification.
    #[must_use]
    pub fn restore_stopped(&self, selection: Selection, destination: Destination<'_>) -> Stopped {
        Stopped {
            client: self.clone(),
            selection,
            completed: destination.completed.to_owned(),
            incomplete: destination.incomplete.to_owned(),
        }
    }
}

impl Stopped {
    #[must_use]
    pub fn hash(&self) -> &str {
        self.selection.metadata.hash()
    }

    async fn verify_files(&self) -> Result<(), Error> {
        let entries = self.client.file_entries(self.hash()).await?;
        let files = self.selection.metadata.files();
        if entries.len() != files.len() {
            return Err(Error::Changed);
        }
        for (index, (entry, file)) in entries.iter().zip(files).enumerate() {
            if entry.index != index
                || entry.name != file.path
                || entry.size != file.length
                || (entry.priority != 0) != self.selection.wanted[index]
            {
                return Err(Error::Changed);
            }
        }
        Ok(())
    }

    /// Recheck the stopped transfer before starting exactly the inspected selection.
    ///
    /// # Errors
    /// Returns an error if the job is missing, changed, or the client request fails.
    pub async fn start(self) -> Result<Start, Error> {
        let hash = self.hash();
        let job = self.client.lookup(hash).await?.ok_or(Error::Unconfirmed)?;
        if matches!(job.state.as_str(), "checkingResumeData" | "checkingDL") {
            return Ok(Start::Checking(self));
        }
        if job.state != "stoppedDL"
            || job.auto_tmm
            || !same_path(&job.save_path, &self.completed)
            || !same_path(&job.download_path, &self.incomplete)
        {
            return Err(Error::Changed);
        }
        self.verify_files().await?;

        let headers = self.client.auth.headers(&self.client.http, None).await?;
        let reply = self
            .client
            .http
            .post_form("api/v2/torrents/start", &[("hashes", hash)], headers, 128)
            .await?;
        if !reply.body.is_empty() && reply.body != b"Ok." {
            return Err(Error::Unconfirmed);
        }
        Ok(Start::Started)
    }
}

fn same_path(left: &str, right: &str) -> bool {
    let normalize = |path: &str| path.trim_end_matches(['/', '\\']).replace('\\', "/");
    normalize(left) == normalize(right)
}

fn valid_path(path: &str) -> bool {
    let absolute = path.starts_with('/')
        || path.starts_with("\\\\")
        || matches!(path.as_bytes(), [drive, b':', b'/' | b'\\', ..] if drive.is_ascii_alphabetic());
    absolute
        && !path.contains(char::is_control)
        && !path.split(['/', '\\']).any(|s| matches!(s, "." | ".."))
}
