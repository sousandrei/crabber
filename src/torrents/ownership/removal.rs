use super::{Client, Database, Error, File, Job, Manager, Metadata, destination, storage};
use crate::media::MediaId;

impl Manager {
    /// All selected titles in the pack, excluding skipped files.
    ///
    /// # Errors
    /// Reports failures reading the saved manifest.
    pub async fn removal_preview(&self, job_id: &str) -> Result<Vec<MediaId>, Error> {
        Ok(self
            .db
            .torrent_files(job_id)
            .await?
            .into_iter()
            .filter_map(|file| file.title)
            .collect())
    }

    /// Clear the entire confirmed selection and queue cleanup, including after a restart.
    ///
    /// # Errors
    /// Rejects partial packs, stale job IDs and unconfirmed submissions.
    pub async fn remove(&self, job_id: &str, confirmed: &[MediaId]) -> Result<(), Error> {
        self.queue_removal(job_id, confirmed, None).await
    }

    pub(crate) async fn queue_removal(
        &self,
        job_id: &str,
        confirmed: &[MediaId],
        guard: Option<&str>,
    ) -> Result<(), Error> {
        let hash = self
            .db
            .begin_removal(job_id, confirmed, guard)
            .await?
            .ok_or(Error::Confirmation)?;
        self.progress.forget(&hash, job_id).await;
        self.jobs
            .schedule(&hash, time::OffsetDateTime::now_utc(), None)
            .await?;
        Ok(())
    }

    /// Check torrent coverage. Library availability is checked separately by Jellyfin.
    ///
    /// # Errors
    /// Reports failures reading the shared selection.
    pub async fn wanted_without_transfer(&self, title: MediaId) -> Result<bool, Error> {
        Ok(self.db.wanted_without_transfer(title).await?)
    }

    /// Reconcile one transfer when an external change is observed.
    ///
    /// # Errors
    /// Reports failures scheduling the ownership check.
    pub async fn refresh(&self, hash: &str) -> Result<(), Error> {
        if self.db.torrent(hash).await?.is_some() {
            self.jobs.enqueue(hash).await?;
        }
        Ok(())
    }
}

pub(super) async fn recover_file(db: &Database, local: &Job, file: &File) -> Result<bool, Error> {
    let (Some(id), Some(stamp)) = (file.title, &file.stamp) else {
        return Ok(false);
    };
    let source = crate::database::publishing::Source {
        file: file.path.clone(),
        stamp: stamp.clone(),
        bytes: Some(file.bytes),
        folder: Some(local.completed.clone()),
    };
    let result =
        crate::library::publish::recover(db, id, std::path::Path::new(&local.completed), source)
            .await
            .map_err(|_| Error::UnsafeOutput)?;
    Ok(result == Some(crate::library::publish::Recovery::Original))
}

pub(super) async fn refresh_manifest(
    db: &Database,
    client: &Client,
    job: &Job,
    local: &Job,
    complete: bool,
    repair: bool,
) -> Result<bool, Error> {
    let manifest = client.manifest(&job.hash).await?;
    let mut files = db.torrent_files(&job.id).await?;
    if files.len() != manifest.files().len() {
        return Err(Error::UnsafeOutput);
    }

    let mut changed = false;
    let mut restored = false;
    for (saved, current) in files.iter_mut().zip(manifest.files()) {
        if u64::try_from(saved.bytes).ok() != Some(current.length) {
            return Err(Error::UnsafeOutput);
        }
        if saved.path != current.path {
            saved.path.clone_from(&current.path);
            changed = true;
        }
        if repair {
            restored |= recover_file(db, local, saved).await?;
        }
        if complete && saved.title.is_some() {
            let previous = saved.stamp.clone();
            storage::capture(local, saved).await?;
            changed |= previous != saved.stamp;
        }
    }
    if changed {
        db.update_manifest(local, &files).await?;
    }
    Ok(restored)
}

pub(super) async fn cleanup(
    db: &Database,
    client: &Client,
    job: &Job,
    roots: &super::Roots,
) -> Result<(), Error> {
    let local = roots.local(job)?;
    // Completion or a rename can race the user's confirmation.
    if let Some(remote) = client.lookup(&job.hash).await? {
        if !remote.matches_destination(&destination(job)) {
            return Err(Error::UnsafeOutput);
        }
        refresh_manifest(db, client, job, &local, remote.state.ends_with("UP"), false).await?;
    }
    if db.shared_output(job).await? {
        return Err(Error::UnsafeOutput);
    }
    let files = db.torrent_files(&job.id).await?;
    storage::preflight(&local, &files).await?;
    let expected = metadata(job, &files)?;
    if !db.removal_safe(&job.id).await.unwrap_or(false) {
        return Err(Error::Pending);
    }
    client.remove(&expected, destination(job)).await?;

    if storage::absent(&local, &files, true).await? {
        db.finish_torrent(&local, &files, true).await?;
    }
    Ok(())
}

fn metadata(job: &Job, files: &[File]) -> Result<Metadata, Error> {
    let files = files
        .iter()
        .map(|file| {
            Ok(qbittorrent::File {
                path: file.path.clone(),
                length: u64::try_from(file.bytes).map_err(|_| Error::UnsafeOutput)?,
            })
        })
        .collect::<Result<Vec<_>, Error>>()?;
    Ok(Metadata::restore(job.hash.clone(), files)?)
}
