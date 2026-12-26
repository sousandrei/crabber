use crate::{Client, Destination, Error, File, Metadata};

impl Client {
    /// Read current names in file-index order, including skipped files.
    ///
    /// # Errors
    /// Rejects invalid selectors, unsafe names and ambiguous file indexes.
    pub async fn manifest(&self, hash: &str) -> Result<Metadata, Error> {
        let entries = self.file_entries(hash).await?;
        let files = entries
            .into_iter()
            .enumerate()
            .map(|(index, entry)| {
                if entry.index != index {
                    return Err(Error::Changed);
                }
                Ok(File {
                    path: entry.name,
                    length: entry.size,
                })
            })
            .collect::<Result<_, _>>()?;
        Metadata::restore(hash.to_owned(), files)
    }

    /// Remove one verified transfer and its data. A retry always checks for absence first.
    ///
    /// # Errors
    /// Reports changed ownership, a changed manifest, or unconfirmed removal.
    pub async fn remove(
        &self,
        expected: &Metadata,
        destination: Destination<'_>,
    ) -> Result<(), Error> {
        let hash = expected.hash();
        let Some(torrent) = self.lookup(hash).await? else {
            return Ok(());
        };
        if !torrent.matches_destination(&destination)
            || self.manifest(hash).await?.files() != expected.files()
        {
            return Err(Error::Changed);
        }

        // Removing the torrent also ends seeding. Never send a bulk selector.
        let headers = self.auth.headers(&self.http, None).await?;
        let reply = self
            .http
            .post_form(
                "api/v2/torrents/delete",
                &[("hashes", hash), ("deleteFiles", "true")],
                headers,
                128,
            )
            .await?;
        if (!reply.body.is_empty() && reply.body != b"Ok.") || self.lookup(hash).await?.is_some() {
            return Err(Error::Unconfirmed);
        }
        Ok(())
    }
}
