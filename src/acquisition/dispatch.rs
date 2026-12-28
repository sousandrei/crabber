mod releases;
use super::{Availability, Error, Manager, Progress, Request, Wanted, rank};
use crate::database::nzb::Swap;
use crate::{database::acquisition::Transfer, indexers::Candidate, torrents::Plan};
use std::path::PathBuf;
use znab::Protocol;

enum Payload {
    Torrent(Plan),
    Nzb(Vec<u8>),
}

impl Payload {
    fn reservation(&self, candidate: &Candidate, swap: bool) -> Option<(u64, i64)> {
        let size = match self {
            Self::Torrent(plan) => plan.selected_bytes(),
            Self::Nzb(_) if swap && candidate.size() == 0 => return None,
            Self::Nzb(_) => candidate.size(),
        };
        Some((size, i64::try_from(size).ok()?))
    }
}

fn fingerprint(candidate: &Candidate) -> String {
    format!(
        "{:?}:{}:{}",
        candidate.protocol(),
        candidate.title().to_lowercase(),
        candidate.size()
    )
}

impl Progress {
    fn selected(&self, reason: Option<&str>, fingerprint: String, quality: super::Quality) -> Self {
        let mut next = self.clone();
        // Keep the choice across retirement, then consume it on submission.
        next.choice = self
            .choice
            .clone()
            .filter(|_| reason.is_some())
            .map(|choice| super::Choice {
                transfer: None,
                remaining: 0,
                ..choice
            });
        next.shortage = None;
        next.unavailable_matches = 0;
        next.retries = 0;
        if let Some(reason) = reason {
            if let Some(old) = next.current.take() {
                next.replacement_reasons
                    .insert(next.failed.len(), reason.to_owned());
                next.failed.push(old);
            }
        } else {
            next.current = Some(fingerprint);
            next.quality = Some(quality);
        }
        next
    }
}

impl Manager {
    async fn prepare(
        &self,
        item: &Candidate,
        wanted: &Wanted<'_>,
    ) -> Result<Payload, &'static str> {
        match item.protocol() {
            Protocol::Torrent => {
                let client = &self
                    .torrents
                    .as_ref()
                    .ok_or("torrent client unavailable")?
                    .client;
                let link = item.resolve().await.map_err(|_| "link resolution failed")?;
                let metadata = if link.starts_with("magnet:?") {
                    tracing::info!(indexer = item.source(), "requesting magnet metadata");
                    match client
                        .await_magnet(&link)
                        .await
                        .map_err(|_| "magnet inspection failed")?
                    {
                        qbittorrent::Inspection::Ready(meta) => meta,
                        qbittorrent::Inspection::Pending { .. } => {
                            return Err("magnet metadata still pending");
                        }
                    }
                } else {
                    let bytes = item
                        .download(&link)
                        .await
                        .map_err(|_| "torrent file unavailable")?;
                    client
                        .inspect_file(bytes)
                        .await
                        .map_err(|_| "torrent inspection failed")?
                };

                // Never change file priorities on an existing pack or reserve it twice.
                if self
                    .db
                    .torrent(metadata.hash())
                    .await
                    .map_err(|_| "ownership check failed")?
                    .is_some()
                    || client
                        .lookup(metadata.hash())
                        .await
                        .map_err(|_| "torrent lookup failed")?
                        .is_some()
                {
                    return Err("torrent already present");
                }

                let s = item.settings();
                let limits = qbittorrent::Seeding::new(s.ratio, s.minutes, s.inactive)
                    .map_err(|_| "invalid seeding limits")?;
                let plan = Plan::prepare(metadata, wanted).map_err(|_| "file selection failed")?;
                Ok(Payload::Torrent(plan.with_source_limits(limits)))
            }
            Protocol::Usenet => {
                self.usenet
                    .as_ref()
                    .ok_or("Usenet client unavailable")?
                    .check()
                    .await
                    .map_err(|_| "Usenet client check failed")?;
                let data = item
                    .download(&item.details().link)
                    .await
                    .map_err(|_| "NZB unavailable")?;
                if !znab::valid_nzb(&data) {
                    return Err("invalid NZB");
                }
                Ok(Payload::Nzb(data))
            }
        }
    }

    async fn prepare_match(&self, item: &Candidate, wanted: &Wanted<'_>) -> Option<Payload> {
        self.prepare(item, wanted)
            .await
            .inspect_err(|reason| {
                tracing::info!(indexer = item.source(), reason, "skipping matching release");
            })
            .ok()
    }

    async fn free(&self, protocol: Protocol) -> Result<i64, Error> {
        let path = match protocol {
            Protocol::Torrent => PathBuf::from(self.media.as_ref().ok_or(Error::Client)?),
            Protocol::Usenet => self
                .usenet
                .as_ref()
                .ok_or(Error::Client)?
                .folder()
                .to_owned(),
        };
        let free = tokio::task::spawn_blocking(move || fs2::available_space(path))
            .await
            .map_err(|_| Error::Storage)?
            .map_err(|_| Error::Storage)?;
        Ok(i64::try_from(free).unwrap_or(i64::MAX))
    }

    async fn confirm(
        &self,
        current: &Transfer,
        observed: (bool, u64),
        manual: bool,
    ) -> Result<&'static str, Error> {
        if let Some(hash) = &current.hash {
            let manager = self.torrents.as_ref().ok_or(Error::Client)?;
            if !manager.confirms(hash, &current.id, observed, manual).await {
                return Err(Error::Pending);
            }
            return Ok(if manual {
                "Manually replaced"
            } else if observed.0 {
                "Quality upgrade"
            } else {
                "Torrent stalled"
            });
        }

        let manager = self.usenet.as_ref().ok_or(Error::Client)?;
        let job = self.db.nzb_job(&current.id).await?.ok_or(Error::Pending)?;
        if job.state != current.state {
            return Err(Error::Pending);
        }
        let reason = manager.confirm_reason(&job).await.ok_or(Error::Pending)?;
        Ok(if manual { "Manually replaced" } else { reason })
    }

    async fn retire(&self, current: &Transfer) -> Result<(), Error> {
        if let Some(hash) = &current.hash {
            self.torrents
                .as_ref()
                .ok_or(Error::Client)?
                .retire(hash, &current.id)
                .await?;
        } else {
            self.usenet
                .as_ref()
                .ok_or(Error::Client)?
                .retire(&current.id)
                .await?;
        }
        Ok(())
    }

    async fn eligible(&self, current: &Transfer) -> Option<(bool, u64)> {
        if current.state == "Removing" {
            return None;
        }
        if let Some(hash) = &current.hash {
            return self.torrents.as_ref()?.replaceable(hash).await;
        }
        match current.state.as_str() {
            "Completed" => Some((true, 0)),
            "Needs replacement" => Some((false, 0)),
            _ => None,
        }
    }

    async fn submit(
        &self,
        payload: Payload,
        title: &str,
        wanted: &Wanted<'_>,
        swap: Option<&Swap>,
    ) -> Result<bool, Error> {
        Ok(match payload {
            Payload::Torrent(plan) => self
                .torrents
                .as_ref()
                .ok_or(Error::Client)?
                .submit(plan, self.media.as_deref().ok_or(Error::Client)?)
                .await
                .is_ok(),
            Payload::Nzb(data) => self
                .usenet
                .as_ref()
                .ok_or(Error::Client)?
                .submit(title, data, wanted, swap)
                .await
                .is_ok(),
        })
    }

    pub(crate) async fn reconcile(&self, id: &str) -> Result<(), Error> {
        let _work = self.enter(id)?;
        let Some(record) = self.db.acquisition(id).await? else {
            return Ok(());
        };
        if record.count == 0 {
            return self
                .prune_group(id, serde_json::from_str(&record.progress)?)
                .await;
        }
        let req: Request = serde_json::from_str(&record.request)?;
        if usize::try_from(record.count).ok() != Some(req.titles.len()) {
            return Err(Error::Invalid);
        }
        let mut state: Progress = serde_json::from_str(&record.progress)?;
        let current = self.db.current_transfer(id).await?;
        let observed = if let Some(choice) = &state.choice {
            if current.as_ref().is_some_and(|job| job.state == "Removing") {
                return Ok(());
            }
            let valid = match (&current, &choice.transfer) {
                (Some(job), Some(expected)) if job.id == *expected => {
                    match self.manual_status(&req, job).await {
                        Ok(left) => left == choice.remaining,
                        Err(Error::Invalid) => false,
                        Err(e) => return Err(e),
                    }
                }
                (None, None) => true,
                _ => false,
            };
            if !valid {
                state.choice = None;
                self.db
                    .save_progress(id, &serde_json::to_string(&state)?)
                    .await?;
                return self.later(id, 60).await;
            }
            (false, choice.remaining)
        } else if let Some(job) = &current {
            let Some(status) = self.eligible(job).await else {
                return Ok(());
            };
            if status.0
                && (req.availability != Availability::Upgrade || state.quality >= Some(req.quality))
            {
                return Ok(());
            }
            status
        } else {
            (false, 0)
        };

        // Keep future episodes wanted without searching for them or blocking aired siblings.
        if current.is_none() && req.query.season.is_some() {
            if req.titles.len() == 1 {
                if self.db.defer_episode(id).await? {
                    return Ok(());
                }
            } else if self.db.has_unaired(id).await?
                || (self.torrents.is_none()
                    && self.db.partial_season(id).await?
                    && self.db.season_swap(id).await?.is_none())
            {
                self.split_episodes(id, &req, None, 0).await?;
                return Ok(());
            }
        }

        if current.is_none() && self.already_present(id, &req).await? {
            return Ok(());
        }
        self.select(id, &req, state, current.as_ref(), observed)
            .await
    }

    async fn already_present(&self, id: &str, req: &Request) -> Result<bool, Error> {
        let Some(library) = self.db.library.get() else {
            return Ok(false);
        };
        for &(title, _) in &req.titles {
            match library
                .lookup(&self.db, crate::media::TitleId::Media(title), None)
                .await
            {
                Ok(None) => continue,
                Ok(Some(_)) if req.titles.len() > 1 => {
                    return self.split_episodes(id, req, None, 0).await;
                }
                Ok(Some(_)) => {
                    // A missed removal notification will be caught by a scoped check.
                    self.later(id, 86_400).await?;
                }
                Err(_) => {
                    // A failed lookup is not evidence that the file is absent.
                    self.later(id, 60).await?;
                }
            }
            return Ok(true);
        }
        Ok(false)
    }

    async fn still_pending(
        &self,
        id: &str,
        req: &Request,
        current: Option<&Transfer>,
    ) -> Result<bool, Error> {
        if current.is_none() && req.query.season.is_some() && self.db.has_unaired(id).await? {
            // The provider postponed an episode during release search. The
            // metadata transaction queued a fresh reconciliation.
            return Ok(false);
        }
        let job = self.db.current_transfer(id).await?;
        if job.as_ref().map(|t| &t.id) != current.map(|t| &t.id) {
            return Ok(false);
        }
        Ok(self
            .db
            .acquisition(id)
            .await?
            .is_some_and(|a| usize::try_from(a.count).ok() == Some(req.titles.len())))
    }

    async fn search(
        &self,
        req: &Request,
        state: &Progress,
        replacing: bool,
    ) -> crate::indexers::Results {
        let protocols = self.protocols();
        let usable = |item: &Candidate| {
            let key = fingerprint(item);
            (!replacing || state.current.as_ref() != Some(&key)) && !state.failed.contains(&key)
        };
        let enough = |releases: &[Candidate]| {
            rank::rank(req, releases.to_vec(), &self.codecs, &self.audio)
                .iter()
                .any(|(_, item)| usable(item))
        };
        let mut results = self
            .indexers
            .search_until(req.query.clone(), &protocols, enough)
            .await;
        results.releases.retain(usable);
        // An episode may only be listed by the provider's broader season query.
        if req.query.episode.is_some() && !rank::has_episode(req, &results.releases) {
            let mut query = req.query.clone();
            query.episode = None;
            let season = self.indexers.search_until(query, &protocols, enough).await;
            results.timed_out |= season.timed_out;
            results.errors.extend(season.errors);
            results
                .releases
                .extend(season.releases.into_iter().filter(usable));
        }
        results
    }

    async fn archive_safe(&self, id: &str, swap: Option<&Swap>) -> Result<bool, Error> {
        if !self.db.partial_season(id).await? {
            return Ok(swap.is_none());
        }
        Ok(swap.is_some() && self.db.season_swap(id).await?.as_ref() == swap)
    }

    async fn candidates(
        &self,
        id: &str,
        req: &Request,
        releases: &[Candidate],
        state: &Progress,
        replacing: bool,
        manual: bool,
    ) -> Result<Option<(Vec<(rank::Score, Candidate)>, Option<Swap>)>, Error> {
        let group = req.query.season.is_some() && req.query.episode.is_none();
        let partial = (group || req.allow_pack) && self.db.partial_season(id).await?;
        let fallback = !manual && group && !replacing && !state.target_only;
        let mode = if manual {
            rank::Mode::Manual
        } else {
            rank::Mode::Automatic
        };
        let mut ranked = rank::ranked(req, releases.to_vec(), &self.codecs, &self.audio, mode);
        if fallback
            && partial
            && self
                .split_available(id, req, releases, state.retries)
                .await?
        {
            return Ok(None);
        }
        let mut swap = None;
        if partial {
            ranked.retain(|(score, c)| score.coverage != 3 || c.protocol() == Protocol::Torrent);
            if !replacing
                && self.usenet.is_some()
                && let Some(plan) = self.db.season_swap(id).await?
            {
                let mut pack = req.clone();
                pack.query.episode = None;
                ranked.extend(
                    rank::ranked(&pack, releases.to_vec(), &self.codecs, &self.audio, mode)
                        .into_iter()
                        .filter(|(s, c)| s.coverage == 3 && c.protocol() == Protocol::Usenet),
                );
                swap = Some(plan);
            }
        }
        tracing::info!(
            acquisition = id,
            results = releases.len(),
            matches = ranked.len(),
            "release search finished"
        );
        Ok(Some((ranked, swap)))
    }

    async fn select(
        &self,
        id: &str,
        req: &Request,
        mut state: Progress,
        current: Option<&Transfer>,
        observed: (bool, u64),
    ) -> Result<(), Error> {
        tracing::info!(acquisition = id, "searching indexers");
        let results = if state.choice.is_some() {
            self.manual_results(id, req, &state).await
        } else {
            self.search(req, &state, current.is_some()).await
        };
        let manual = state.choice.is_some();
        state.incomplete_search = results.timed_out || !results.errors.is_empty();
        state.shortage = None;
        state.unavailable_matches = 0;
        let episodes = req.episodes();
        let wanted = if episodes.is_empty() {
            Wanted::Movie(req.titles[0].0)
        } else {
            Wanted::Episodes(&episodes)
        };
        let Some((ranked, swap)) = self
            .candidates(
                id,
                req,
                &results.releases,
                &state,
                current.is_some(),
                manual,
            )
            .await?
        else {
            return Ok(());
        };
        for (score, candidate) in ranked {
            if !manual && (state.target_only || observed.0) && score.quality != req.quality {
                continue;
            }
            let Some(payload) = self.prepare_match(&candidate, &wanted).await else {
                state.unavailable_matches += 1;
                continue;
            };
            let Some((size, bytes)) = payload.reservation(&candidate, swap.is_some()) else {
                continue;
            };

            let _guard = self.dispatch.lock().await;
            let free = self.free(candidate.protocol()).await?;
            if !self.still_pending(id, req, current).await? {
                return Ok(());
            }
            if matches!(payload, Payload::Nzb(_))
                && score.coverage == 3
                && !self.archive_safe(id, swap.as_ref()).await?
            {
                continue;
            }
            let reason = match current {
                Some(job) => Some(self.confirm(job, observed, manual).await?),
                None => None,
            };
            let mut next = state.selected(reason, fingerprint(&candidate), score.quality);
            next.target_only = observed.0;
            let available = self
                .db
                .reserve_space(
                    id,
                    bytes,
                    free,
                    &serde_json::to_string(&next)?,
                    current.map(|job| job.id.as_str()),
                )
                .await?;
            if available < bytes {
                state
                    .shortage
                    .get_or_insert((size, available.unsigned_abs()));
                continue;
            }

            if let Some(job) = current {
                self.later(id, 30).await?;
                return self.retire(job).await;
            }
            let plan = swap.as_ref().filter(|_| score.coverage == 3);
            let submitted = self
                .submit(payload, &req.query.title, &wanted, plan)
                .await?;
            tracing::info!(acquisition = id, submitted, "download submission finished");
            if submitted || self.db.current_transfer(id).await?.is_some() {
                return Ok(());
            }
            state.unavailable_matches += 1;
        }

        if state.choice.take().is_some() {
            state.unavailable_matches = usize::from(state.shortage.is_none());
            return self.retry_search(id, state, current.is_some()).await;
        }
        self.fallback(id, req, state, current.is_some(), &results.releases)
            .await
    }

    async fn fallback(
        &self,
        id: &str,
        req: &Request,
        state: Progress,
        replacing: bool,
        releases: &[Candidate],
    ) -> Result<(), Error> {
        if !replacing
            && req.query.season.is_some()
            && req.query.episode.is_none()
            && !state.target_only
            && !self.db.partial_season(id).await?
            && self
                .split_available(id, req, releases, state.retries)
                .await?
        {
            return Ok(());
        }
        self.retry_search(id, state, replacing).await
    }

    async fn retry_search(
        &self,
        id: &str,
        mut state: Progress,
        replacing: bool,
    ) -> Result<(), Error> {
        if !replacing {
            self.db.release_space(id).await?;
        }
        let seconds = if replacing {
            (7200_i64 << state.retries.min(4)).min(86400)
        } else {
            300
        };
        state.retries = state.retries.saturating_add(1);
        self.db
            .save_progress(id, &serde_json::to_string(&state)?)
            .await?;
        self.later(id, seconds).await
    }
}

#[cfg(test)]
mod tests;
