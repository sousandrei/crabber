use super::Manager;
use crate::{
    database::capacity::estimated_bytes,
    library::Target,
    media::{MediaId, TitleId},
};
use anyhow::{Context, Result, ensure};
use time::{Duration, OffsetDateTime};

pub(crate) struct Candidate {
    pub id: String,
    pub titles: Vec<MediaId>,
    pub bytes: u64,
}

struct Review {
    candidate: Candidate,
    torrent: bool,
    targets: Vec<Target>,
    history: Vec<(String, Option<i64>)>,
}

impl Manager {
    pub(crate) async fn repair_downloads(&self) -> Result<()> {
        // A reservation can legitimately have no owner while submission is in flight.
        {
            let _guard = self.dispatch.lock().await;
            self.db.repair_reservations().await?;
        }
        self.db.repair_retention().await?;
        crate::library::recover(&self.db).await;
        Ok(())
    }

    async fn review(&self, job: &str) -> Result<Option<Review>> {
        let units = self.db.retention_units(job).await?;
        let Some(first) = units.first() else {
            return Ok(None);
        };
        let requester_only = matches!(
            self.db.history.get(),
            Some(crate::configuration::History::Requester)
        );
        if units
            .iter()
            .any(|u| u.expires_at.is_none() || (requester_only && u.requested_by.is_none()))
        {
            return Ok(None);
        }
        let torrent = first.torrent_id.is_some();
        let titles = units
            .iter()
            .map(|u| u.title_id.parse::<MediaId>())
            .collect::<Result<Vec<_>, _>>()?;
        let Some(key) = self.db.request_for(titles[0]).await? else {
            return Ok(None);
        };
        if self.db.selection_scope(&key).await?.len() != titles.len()
            || self
                .db
                .current_transfer(&key)
                .await?
                .is_none_or(|t| t.id != job || t.state == "Removing")
        {
            return Ok(None);
        }

        let library = self.db.library.get().context("Jellyfin unavailable")?;
        let mut targets = Vec::new();
        let mut bytes = 0u64;
        for (unit, id) in units.iter().zip(&titles) {
            let title = TitleId::Media(*id);
            let path = self
                .playback_path(title)
                .await?
                .context("missing verified output")?;
            if self.db.jellyfin_item(title).await?.is_none() {
                library.lookup(&self.db, title, Some(&path)).await?;
            }
            let item = self
                .db
                .jellyfin_item(title)
                .await?
                .context("waiting for Jellyfin")?;
            bytes = bytes.saturating_add(
                estimated_bytes(unit.bytes, unit.stamp.as_deref()).context("unverified size")?,
            );
            targets.push(Target {
                item,
                path,
                requester: unit.requested_by.clone(),
                completed: unit.completed_at,
            });
        }
        let watched = library.history(&self.db, &targets).await?;
        let history = units.into_iter().map(|u| u.title_id).zip(watched).collect();
        let candidate = Candidate {
            id: job.to_owned(),
            titles,
            bytes,
        };
        Ok(Some(Review {
            candidate,
            torrent,
            targets,
            history,
        }))
    }

    pub(crate) async fn review_cleanup(&self, adult: bool) -> Result<Vec<Candidate>> {
        let audience = if adult { "adult" } else { "general" };
        let jobs = self.db.cleanup_jobs(audience).await?;
        let mut candidates = Vec::new();
        let mut incomplete = false;
        for job in jobs {
            let review = match self.review(&job).await {
                Ok(Some(review)) => review,
                Ok(None) => continue,
                Err(_) => {
                    incomplete = true;
                    continue;
                }
            };
            if review.history.iter().all(|(_, at)| at.is_some()) {
                let library = self.db.library.get().context("Jellyfin unavailable")?;
                if !library.playing(&self.db, &review.targets).await? {
                    candidates.push(review.candidate);
                }
            }
        }
        // Keep verified choices usable, but never report an outage as an empty library.
        ensure!(
            !incomplete || !candidates.is_empty(),
            "cleanup review incomplete"
        );
        Ok(candidates)
    }

    pub(super) async fn expire(&self, job: &str) -> Result<()> {
        self.cleanup(job, None).await?;
        Ok(())
    }

    // Early cleanup requires the exact reviewed pack and a fresh watched check.
    pub(crate) async fn cleanup(&self, job: &str, confirmed: Option<&[MediaId]>) -> Result<bool> {
        let Some(review) = self.review(job).await? else {
            return Ok(false);
        };
        let ids = &review.candidate.titles;
        if let Some(confirmed) = confirmed {
            let mut selected = confirmed.to_vec();
            selected.sort_unstable();
            if selected != *ids || review.history.iter().any(|(_, at)| at.is_none()) {
                return Ok(false);
            }
        }

        let library = self.db.library.get().context("Jellyfin unavailable")?;

        let now = OffsetDateTime::now_utc();
        let key = self
            .db
            .request_for(ids[0])
            .await?
            .context("selection gone")?;
        let transfer = self
            .db
            .current_transfer(&key)
            .await?
            .context("transfer gone")?;
        ensure!(
            transfer.id == job && transfer.state != "Removing",
            "transfer changed"
        );
        let intact = if let Some(hash) = transfer.hash {
            self.torrents
                .as_ref()
                .context("torrent client unavailable")?
                .intact(&hash, job)
                .await?
        } else {
            self.usenet
                .as_ref()
                .context("Usenet client unavailable")?
                .intact(job)
                .await?
        };
        ensure!(intact, "managed files unavailable");

        let active = library.playing(&self.db, &review.targets).await?;
        // Never wait behind a lengthy submission with a stale playback snapshot.
        let _dispatch = self.dispatch.try_lock().context("dispatch busy")?;
        let _guard = self
            .db
            .retention_changes
            .try_lock()
            .context("policy changing")?;
        let Some(latest) = self.db.record_history(job, &review.history).await? else {
            return Ok(false);
        };
        if confirmed.is_none() && latest > now.unix_timestamp() {
            self.expiry
                .schedule(job, OffsetDateTime::from_unix_timestamp(latest)?, None)
                .await?;
            return Ok(false);
        }
        ensure!(
            self.db
                .current_transfer(&key)
                .await?
                .is_some_and(|t| t.id == job && t.state != "Removing"),
            "transfer changed"
        );
        if active {
            self.expiry
                .schedule(job, now + Duration::minutes(5), None)
                .await?;
            return Ok(false);
        }
        let guard =
            serde_json::to_string(&review.targets.iter().map(|t| &t.item).collect::<Vec<_>>())?;
        if review.torrent {
            self.torrents
                .as_ref()
                .context("torrent client unavailable")?
                .queue_removal(job, ids, Some(&guard))
                .await?;
        } else {
            self.usenet
                .as_ref()
                .context("Usenet client unavailable")?
                .queue_removal(job, ids, Some(&guard))
                .await?;
        }
        tracing::info!(
            automatic = confirmed.is_none(),
            torrent = review.torrent,
            "retention cleanup queued"
        );
        Ok(true)
    }
}
