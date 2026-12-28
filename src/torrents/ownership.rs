pub(super) mod paths;
mod removal;
mod storage;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use paths::Roots;
use qbittorrent::{Client, Destination, Metadata, Start};
use uuid::Uuid;

use super::{Error, Plan, View, Viewer, progress::Tracker};
use crate::{
    Database,
    database::torrents::{File, Job, Stage},
    scheduler::{Jobs, Scheduler},
};

pub(super) const TAG: &str = "crabber";
const KIND: &str = "torrent_ownership";
const AUDIT: &str = "audit";

#[derive(Clone)]
pub struct Manager {
    db: Arc<Database>,
    pub(crate) client: Client,
    jobs: Jobs,
    progress: Tracker,
    roots: Roots,
}

impl Manager {
    pub(crate) async fn intact(&self, hash: &str, id: &str) -> Result<bool, Error> {
        let Some(job) = self.db.torrent(hash).await? else {
            return Ok(false);
        };
        if job.id != id || job.stage != Stage::Managed {
            return Ok(false);
        }
        let local = self.roots.local(&job)?;
        let mut files = self.db.torrent_files(id).await?;
        for file in files.iter_mut().filter(|file| file.title.is_some()) {
            if file.stamp.is_none() {
                return Ok(false);
            }
            storage::capture(&local, file).await?;
        }
        Ok(true)
    }

    pub(crate) async fn verified_path(
        &self,
        hash: &str,
        id: crate::media::MediaId,
    ) -> sqlx::Result<Option<std::path::PathBuf>> {
        let Some(job) = self.db.torrent(hash).await? else {
            return Ok(None);
        };
        let Ok(local) = self.roots.local(&job) else {
            return Ok(None);
        };
        let files = self.db.torrent_files(&job.id).await?;
        Ok(files
            .into_iter()
            .find(|f| f.title == Some(id) && f.stamp.is_some())
            .map(|file| std::path::Path::new(&local.completed).join(file.path)))
    }

    pub(crate) async fn stalled_remaining(&self, hash: &str) -> Option<u64> {
        self.progress.stalled_remaining(hash).await
    }

    pub(crate) async fn confirms(
        &self,
        hash: &str,
        id: &str,
        status: (bool, u64),
        manual: bool,
    ) -> bool {
        let Ok(Some(job)) = self.db.torrent(hash).await else {
            return false;
        };
        job.id == id
            && (if manual {
                self.stalled_remaining(hash).await == Some(status.1)
            } else {
                self.replaceable(hash).await == Some(status)
            })
            && self
                .client
                .unchanged(hash, destination(&job), status.0, status.1, manual)
                .await
                .unwrap_or(false)
    }

    pub(crate) async fn replaceable(&self, hash: &str) -> Option<(bool, u64)> {
        self.progress.selection_status(hash).await
    }

    pub(crate) async fn retire(&self, hash: &str, id: &str) -> sqlx::Result<()> {
        self.progress.forget(hash, id).await;
        self.jobs
            .schedule(hash, time::OffsetDateTime::now_utc(), None)
            .await
    }

    pub(crate) async fn register(
        db: Arc<Database>,
        client: Option<Client>,
        scheduler: &mut Scheduler,
        mapping: Option<super::settings::Mapping>,
    ) -> Result<Option<Self>, Error> {
        let roots = Roots::new(mapping)?;
        let paths = roots.clone();
        let database = db.clone();
        let configured = client.clone();
        let progress =
            Tracker::register(db.clone(), scheduler, client.clone(), scheduler.jobs(KIND));
        let tracker = progress.clone();
        let checks = scheduler.jobs(KIND);
        let acquisitions = scheduler.jobs("acquisition");
        let jobs = scheduler.register(KIND, move |hash| {
            let paths = paths.clone();
            let acquisitions = acquisitions.clone();
            let checks = checks.clone();
            let tracker = tracker.clone();
            let db = database.clone();
            let client = configured.clone();
            async move {
                if let Some(client) = client {
                    if hash.is_empty() {
                        warn_about_file_removal(&client).await;
                        clean_tags(&db, &client).await?;
                    } else if hash == AUDIT {
                        audit(&db, &checks).await?;
                    } else if let Some(job) = db.torrent(&hash).await? {
                        let title = db
                            .torrent_files(&job.id)
                            .await?
                            .into_iter()
                            .find_map(|f| f.title);
                        if db.removal_pending(&job.id).await? {
                            tracker.forget(&hash, &job.id).await;
                            removal::cleanup(&db, &client, &job, &paths).await?;
                        } else if !reconcile(&db, &client, &hash, &paths).await? {
                            tracker.forget(&hash, &job.id).await;
                        } else if let Some(job) = db.torrent(&hash).await? {
                            tracker.track(job, false).await?;
                        }
                        if db.torrent(&hash).await?.is_none()
                            && let Some(title) = title
                            && let Some(id) = db.request_for(title).await?
                        {
                            acquisitions
                                .schedule(&id, time::OffsetDateTime::now_utc(), None)
                                .await?;
                        }
                    }
                }
                Ok(())
            }
        });

        let Some(client) = client else {
            return Ok(None);
        };
        for hash in db.torrent_hashes().await? {
            if let Some(job) = db.torrent(&hash).await? {
                if job.stage == Stage::Managed && !db.removal_pending(&job.id).await? {
                    progress.track(job, true).await?;
                } else {
                    jobs.enqueue(&hash).await?;
                }
            }
        }
        jobs.enqueue("").await?;
        jobs.ensure_recurring(
            AUDIT,
            time::OffsetDateTime::now_utc() + time::Duration::DAY,
            std::num::NonZeroU32::new(86400).unwrap(),
        )
        .await?;
        Ok(Some(Self {
            db,
            client,
            jobs,
            progress,
            roots,
        }))
    }

    /// Share a progress refresh while this view is open.
    ///
    /// # Errors
    /// Reports failures to schedule the initial refresh.
    pub async fn observe(&self, view: View) -> sqlx::Result<Viewer> {
        let viewer = self.progress.open(view).await?;
        for hash in self.progress.completed(view).await {
            self.jobs.enqueue(&hash).await?;
        }
        Ok(viewer)
    }

    /// Bring forward a scheduled retry for an active stalled job.
    ///
    /// # Errors
    /// Reports failures to persist the new deadline or queue recovery.
    pub async fn retry_stalled(&self, job_id: &str) -> Result<bool, Error> {
        Ok(self.progress.retry(job_id).await?)
    }

    /// Reserve the inspected release before asking the client to add it stopped.
    /// The scheduler verifies ownership and starts the transfer.
    ///
    /// # Errors
    /// Reports duplicate reservations, storage failures or client errors.
    pub async fn submit(&self, plan: Plan, media_root: &str) -> Result<String, Error> {
        let (job, files) = plan.record(self.roots.remote(media_root)?)?;
        if !self.db.reserve_torrent(&job, &files).await? {
            return Err(Error::Reserved);
        }

        let client = self.client.clone().with_seeding(plan.source_limits);
        if plan.source_limits != qbittorrent::Seeding::default() {
            warn_about_file_removal(&client).await;
        }
        let result = client
            .submit_stopped(plan.selection, destination(&job))
            .await;
        match result {
            Ok(_) => {
                self.db.advance_torrent(&job, Stage::Stopped).await?;
            }
            Err(
                error @ (qbittorrent::Error::AlreadyPresent
                | qbittorrent::Error::InvalidDestination),
            ) => {
                self.db.cancel_pending_torrent(&job.id).await?;
                return Err(error.into());
            }
            Err(error) => {
                // A lost add response cannot prove that the torrent was not added.
                self.jobs.enqueue(&job.hash).await?;
                return Err(error.into());
            }
        }
        self.jobs.enqueue(&job.hash).await?;
        Ok(job.hash)
    }
}

impl Plan {
    fn record(&self, media_root: &str) -> Result<(Job, Vec<File>), Error> {
        if media_root.trim().is_empty() {
            return Err(qbittorrent::Error::InvalidDestination.into());
        }
        let root = media_root.trim_end_matches(['/', '\\']);
        let id = Uuid::now_v7().to_string();
        let metadata = self.selection.metadata();
        let job = Job {
            hash: metadata.hash().to_owned(),
            stage: Stage::Pending,
            incomplete: format!("{root}/incomplete/{id}"),
            completed: format!("{root}/{}", self.folder),
            id,
        };
        let files = metadata
            .files()
            .iter()
            .enumerate()
            .map(|(index, file)| {
                Ok::<_, Error>(File {
                    stamp: None,
                    path: file.path.clone(),
                    bytes: i64::try_from(file.length)
                        .map_err(|_| qbittorrent::Error::InvalidSelection)?,
                    title: self.titles.get(&index).copied(),
                })
            })
            .collect::<Result<_, _>>()?;
        Ok((job, files))
    }
}

pub(super) fn destination(job: &Job) -> Destination<'_> {
    Destination {
        incomplete: &job.incomplete,
        completed: &job.completed,
    }
}

async fn warn_about_file_removal(client: &Client) {
    match client.removes_files_at_limit().await {
        Ok(true) => tracing::warn!(
            "qBittorrent can delete wanted files at a seeding limit. Check its share limit action."
        ),
        Ok(false) => {}
        Err(error) => tracing::warn!(%error, "could not check qBittorrent's share limit action"),
    }
}

async fn clean_tags(db: &Database, client: &Client) -> Result<(), Error> {
    for hash in client.tagged(TAG).await? {
        // Even a pending row prevents a tag-only observation from changing ownership.
        if db.torrent(&hash).await?.is_none() {
            client.set_tag(&hash, TAG, false).await?;
        }
    }
    Ok(())
}

// Completed torrents no longer participate in progress polling. Reuse scoped checks
// to catch changes made while nobody is viewing a completed download.
async fn audit(db: &Database, checks: &Jobs) -> Result<(), Error> {
    checks.enqueue("").await?;
    for hash in db.torrent_hashes().await? {
        if db
            .torrent(&hash)
            .await?
            .is_some_and(|job| job.stage == Stage::Managed)
        {
            checks.enqueue(&hash).await?;
        }
    }
    Ok(())
}

async fn reconcile(
    db: &Database,
    client: &Client,
    hash: &str,
    roots: &Roots,
) -> Result<bool, Error> {
    let Some(mut job) = db.torrent(hash).await? else {
        return Ok(false);
    };
    let local = roots.local(&job)?;
    let Some(remote) = client.lookup(hash).await? else {
        // Only a successful hash lookup can release a failed reservation.
        // Confirmed transfers retain ownership of any files left on disk.
        if job.stage == Stage::Pending {
            db.cancel_pending_torrent(&job.id).await?;
        } else {
            let files = db.torrent_files(&job.id).await?;
            for file in &files {
                removal::recover_file(db, &local, file).await?;
            }
            if storage::absent(&local, &files, false).await? && client.lookup(hash).await?.is_none()
            {
                db.finish_torrent(&local, &files, false).await?;
            }
        }
        return Ok(false);
    };
    if !remote.matches_destination(&destination(&job)) {
        return Err(qbittorrent::Error::Changed.into());
    }

    if job.stage == Stage::Pending {
        if !db.advance_torrent(&job, Stage::Stopped).await? {
            return Ok(false);
        }
        job.stage = Stage::Stopped;
    }
    if !remote.has_tag(TAG) {
        client.set_tag(hash, TAG, true).await?;
    }
    if job.stage == Stage::Managed {
        let restored =
            removal::refresh_manifest(db, client, &job, &local, remote.state.ends_with("UP"), true)
                .await?;
        if restored || remote.state == "missingFiles" {
            client.recheck(hash).await?;
        }
        return Ok(true);
    }
    if matches!(remote.state.as_str(), "checkingResumeData" | "checkingDL") {
        return Err(Error::Pending);
    }

    if remote.state == "stoppedDL" {
        let selection = restore(db, &job).await?;
        if db.removal_pending(&job.id).await? {
            return Ok(false);
        }
        let stopped = client.restore_stopped(selection, destination(&job));
        if let Start::Checking(_) = stopped.start().await? {
            return Err(Error::Pending);
        }
    }
    db.advance_torrent(&job, Stage::Managed).await?;
    Ok(true)
}

async fn restore(db: &Database, job: &Job) -> Result<qbittorrent::Selection, Error> {
    let rows = db.torrent_files(&job.id).await?;
    let mut files = Vec::with_capacity(rows.len());
    let mut indices = Vec::new();
    for (index, row) in rows.into_iter().enumerate() {
        if row.title.is_some() {
            indices.push(index);
        }
        files.push(qbittorrent::File {
            path: row.path,
            length: u64::try_from(row.bytes).map_err(|_| qbittorrent::Error::InvalidSelection)?,
        });
    }
    Ok(Metadata::restore(job.hash.clone(), files)?.select(&indices)?)
}
