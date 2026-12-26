use crate::{Client, Error, Torrent};

impl Torrent {
    #[must_use]
    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.split(',').any(|value| value.trim() == tag)
    }
}

impl Client {
    /// Return the hashes carrying one exact tag.
    ///
    /// # Errors
    /// Returns request and decoding errors.
    pub async fn tagged(&self, tag: &str) -> Result<Vec<String>, Error> {
        let body = self
            .query("api/v2/torrents/info", &[("tag", tag)], 16 * 1024 * 1024)
            .await?;
        let jobs: Vec<Torrent> =
            serde_json::from_slice(&body).map_err(|_| Error::InvalidResponse)?;
        Ok(jobs
            .into_iter()
            .filter(|job| job.has_tag(tag))
            .map(|job| job.hash)
            .collect())
    }

    /// Change one tag on one torrent, preserving every other tag.
    ///
    /// # Errors
    /// Rejects bulk selectors, multiple tags and unexpected responses.
    pub async fn set_tag(&self, hash: &str, tag: &str, present: bool) -> Result<(), Error> {
        if hash.len() != 40
            || !hash.bytes().all(|b| b.is_ascii_hexdigit())
            || tag.trim().is_empty()
            || tag.contains([',', '\n', '\r'])
        {
            return Err(Error::InvalidSource);
        }
        let action = if present {
            "api/v2/torrents/addTags"
        } else {
            "api/v2/torrents/removeTags"
        };
        let headers = self.auth.headers(&self.http, None).await?;
        let reply = self
            .http
            .post_form(action, &[("hashes", hash), ("tags", tag)], headers, 128)
            .await?;
        if !reply.body.is_empty() && reply.body != b"Ok." {
            return Err(Error::Unconfirmed);
        }
        Ok(())
    }
}
