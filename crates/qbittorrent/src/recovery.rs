use serde::Deserialize;

use crate::{Client, Destination, Error, Torrent};

impl Torrent {
    #[must_use]
    pub fn fetching_metadata(&self) -> bool {
        matches!(self.state.as_str(), "metaDL" | "forcedMetaDL")
    }

    #[must_use]
    pub fn active_download(&self) -> bool {
        self.fetching_metadata()
            || matches!(
                self.state.as_str(),
                "downloading" | "forcedDL" | "stalledDL"
            )
    }
}

#[derive(Deserialize)]
struct Current {
    #[serde(flatten)]
    torrent: Torrent,
    amount_left: u64,
}

impl Client {
    /// Confirm an observed stall or completed download before replacing it.
    /// # Errors
    /// Invalid selector or client communication failure.
    pub async fn unchanged(
        &self,
        hash: &str,
        destination: Destination<'_>,
        complete: bool,
        left: u64,
        require_stall: bool,
    ) -> Result<bool, Error> {
        let Some(current) = self.lookup_one::<Current>(hash).await? else {
            return Ok(false);
        };
        let t = current.torrent;
        Ok(t.hash == hash
            && t.matches_destination(&destination)
            && current.amount_left == left
            && (!require_stall || t.state == "stalledDL")
            && if complete {
                t.state.ends_with("UP")
            } else {
                t.active_download() && (left > 0 || t.fetching_metadata())
            })
    }

    /// Ask trackers for peers only if a fresh read confirms the observed transfer.
    /// A pause, move, removal or change in remaining bytes invalidates the attempt.
    ///
    /// # Errors
    /// Reports invalid selectors, failed requests and malformed replies.
    pub async fn reannounce_if_unchanged(
        &self,
        hash: &str,
        destination: Destination<'_>,
        remaining: u64,
    ) -> Result<bool, Error> {
        let Some(current) = self.lookup_one::<Current>(hash).await? else {
            return Ok(false);
        };
        let torrent = current.torrent;
        if torrent.hash != hash
            || !torrent.matches_destination(&destination)
            || !torrent.active_download()
            || current.amount_left != remaining
            || (remaining == 0 && !torrent.fetching_metadata())
        {
            return Ok(false);
        }

        let headers = self.auth.headers(&self.http, None).await?;
        let reply = self
            .http
            .post_form(
                "api/v2/torrents/reannounce",
                &[("hashes", hash)],
                headers,
                128,
            )
            .await?;
        if !reply.body.is_empty() && reply.body != b"Ok." {
            return Err(Error::Unconfirmed);
        }
        Ok(true)
    }
}
