use serde::Deserialize;

use super::{Client, Error};

const METADATA_LIMIT: usize = 16 * 1024 * 1024;

pub enum Inspection {
    /// Ask again with the same magnet when the application schedules another check.
    Pending {
        hash: String,
    },
    Ready(Metadata),
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
pub struct File {
    pub path: String,
    pub length: u64,
}

#[derive(Debug)]
pub struct Metadata {
    hash: String,
    info: Info,
}

#[derive(Debug, Deserialize)]
struct Info {
    files: Vec<File>,
    length: u64,
}

#[derive(Deserialize)]
struct Envelope {
    hash: String,
    info: Option<Info>,
}

impl Envelope {
    fn validate(self, pending: bool) -> Result<Inspection, Error> {
        let Self { hash, info } = self;
        if hash.len() != 40 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::InvalidResponse);
        }
        if pending && info.is_none() {
            return Ok(Inspection::Pending { hash });
        }
        let info = info.filter(|_| !pending).ok_or(Error::InvalidResponse)?;
        let total = info.files.iter().try_fold(0_u64, |sum, file| {
            if file.path.contains([':', '\0'])
                || file
                    .path
                    .split(['/', '\\'])
                    .any(|s| matches!(s, "" | "." | ".."))
            {
                return None;
            }
            sum.checked_add(file.length)
        });
        if info.length == 0 || total != Some(info.length) {
            return Err(Error::InvalidResponse);
        }
        Ok(Inspection::Ready(Metadata { hash, info }))
    }
}

impl Metadata {
    /// Revalidate the original manifest saved before submission.
    ///
    /// # Errors
    /// Rejects invalid hashes, unsafe paths and inconsistent lengths.
    pub fn restore(hash: String, files: Vec<File>) -> Result<Self, Error> {
        let length = files
            .iter()
            .try_fold(0_u64, |sum, file| sum.checked_add(file.length))
            .ok_or(Error::InvalidResponse)?;
        let envelope = Envelope {
            hash,
            info: Some(Info { files, length }),
        };
        match envelope.validate(false)? {
            Inspection::Ready(metadata) => Ok(metadata),
            Inspection::Pending { .. } => Err(Error::InvalidResponse),
        }
    }

    #[must_use]
    pub fn hash(&self) -> &str {
        &self.hash
    }

    /// The position in this slice is the file index used for selection.
    #[must_use]
    pub fn files(&self) -> &[File] {
        &self.info.files
    }

    #[must_use]
    pub fn total_bytes(&self) -> u64 {
        self.info.length
    }
}

impl Client {
    /// Cache one uploaded torrent in qBittorrent without adding a transfer.
    ///
    /// # Errors
    /// Reports invalid input, metadata, or a request failure.
    pub async fn inspect_file(&self, bytes: Vec<u8>) -> Result<Metadata, Error> {
        if bytes.is_empty() {
            return Err(Error::InvalidSource);
        }
        let headers = self.auth.headers(&self.http, None).await?;
        let reply = self
            .http
            .upload(
                "api/v2/torrents/parseMetadata",
                "torrents",
                "release.torrent",
                bytes,
                headers,
                METADATA_LIMIT,
            )
            .await?;
        let [entry]: [Envelope; 1] =
            serde_json::from_slice(&reply.body).map_err(|_| Error::InvalidResponse)?;
        match entry.validate(false)? {
            Inspection::Ready(metadata) => Ok(metadata),
            Inspection::Pending { .. } => Err(Error::InvalidResponse),
        }
    }

    /// Give qBittorrent a short window to resolve a magnet without starting a transfer.
    ///
    /// # Errors
    /// Reports inspection failures or a change of identity between responses.
    pub async fn await_magnet(&self, magnet: &str) -> Result<Inspection, Error> {
        let first = self.inspect_magnet(magnet).await?;
        let Inspection::Pending { hash } = first else {
            return Ok(first);
        };

        for seconds in [1, 2, 4, 8] {
            tokio::time::sleep(std::time::Duration::from_secs(seconds)).await;
            match self.inspect_magnet(magnet).await? {
                Inspection::Ready(meta) if hash.eq_ignore_ascii_case(meta.hash()) => {
                    return Ok(Inspection::Ready(meta));
                }
                Inspection::Pending { hash: other } if hash.eq_ignore_ascii_case(&other) => {}
                _ => return Err(Error::InvalidResponse),
            }
        }
        Ok(Inspection::Pending { hash })
    }

    /// Request magnet metadata only. A pending result never starts a payload transfer.
    ///
    /// # Errors
    /// Reports invalid input, metadata, or a request failure.
    pub async fn inspect_magnet(&self, magnet: &str) -> Result<Inspection, Error> {
        let magnet = magnet.trim();
        if !magnet.starts_with("magnet:?") || magnet.contains(char::is_control) {
            return Err(Error::InvalidSource);
        }
        let headers = self.auth.headers(&self.http, None).await?;
        let reply = self
            .http
            .post_form(
                "api/v2/torrents/fetchMetadata",
                &[("source", magnet)],
                headers,
                METADATA_LIMIT,
            )
            .await?;
        let entry: Envelope =
            serde_json::from_slice(&reply.body).map_err(|_| Error::InvalidResponse)?;
        entry.validate(reply.status == 202)
    }
}
