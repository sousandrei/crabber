use super::{Candidate, Error, Manager, Progress, Request, Transfer, fingerprint};
use crate::{
    acquisition::{Choice, Quality},
    indexers::Results,
};
use ring::digest::{SHA256, digest};
use std::collections::BTreeSet;

pub(crate) struct Release {
    pub key: String,
    pub candidate: Candidate,
    pub quality: Quality,
    pub outside_preset: bool,
    pub current: bool,
}

// Only serialize writes for the same acquisition. Never hold the global
// dispatch lock while waiting for indexers.
pub(super) struct Work<'a>(&'a Manager, &'a str);

impl Drop for Work<'_> {
    fn drop(&mut self) {
        self.0.busy.lock().unwrap().remove(self.1);
    }
}

fn key(id: &str, item: &Candidate) -> String {
    let identity = format!(
        "{id}\0{}\0{}\0{}",
        item.source(),
        fingerprint(item),
        item.details().link
    );
    let hash = digest(&SHA256, identity.as_bytes());
    uuid::Uuid::from_slice(&hash.as_ref()[..16])
        .unwrap()
        .simple()
        .to_string()
}

impl Manager {
    pub(super) fn enter<'a>(&'a self, id: &'a str) -> Result<Work<'a>, Error> {
        if !self.busy.lock().unwrap().insert(id.to_owned()) {
            return Err(Error::Pending);
        }
        Ok(Work(self, id))
    }

    pub(super) async fn manual_results(
        &self,
        id: &str,
        req: &Request,
        state: &Progress,
    ) -> Results {
        let protocols = self.protocols();
        let season = async {
            req.query.episode?;
            let mut query = req.query.clone();
            query.episode = None;
            Some(self.indexers.search(query, &protocols).await)
        };
        let (mut results, broader) =
            tokio::join!(self.indexers.search(req.query.clone(), &protocols), season);
        if let Some(other) = broader {
            results.timed_out |= other.timed_out;
            results.errors.extend(other.errors);
            results.releases.extend(other.releases);
        }
        let mut seen = BTreeSet::new();
        results.releases.retain(|item| {
            let release = fingerprint(item);
            let token = key(id, item);
            !state.failed.contains(&release)
                && state.choice.as_ref().is_none_or(|choice| {
                    choice.key == token
                        && (choice.transfer.is_none() || state.current.as_ref() != Some(&release))
                })
                && seen.insert(token)
        });
        results
    }

    pub(super) async fn manual_status(&self, req: &Request, job: &Transfer) -> Result<u64, Error> {
        let scope = self
            .db
            .download_scope(req.titles[0].0)
            .await?
            .ok_or(Error::Invalid)?;
        if scope.id != job.id
            || scope.titles.len() != req.titles.len()
            || !req
                .titles
                .iter()
                .all(|(title, _)| scope.titles.contains(&title.to_string()))
        {
            return Err(Error::Invalid);
        }
        match (&job.hash, job.state.as_str()) {
            (Some(hash), "managed") => self
                .torrents
                .as_ref()
                .ok_or(Error::Client)?
                .stalled_remaining(hash)
                .await
                .ok_or(Error::Invalid),
            (None, "Needs replacement") => Ok(0),
            _ => Err(Error::Invalid),
        }
    }

    async fn context(&self, id: &str, download: &str) -> Result<(Request, Progress, u64), Error> {
        let record = self.db.acquisition(id).await?.ok_or(Error::Invalid)?;
        let req: Request = serde_json::from_str(&record.request)?;
        let state: Progress = serde_json::from_str(&record.progress)?;
        if !req.valid()
            || usize::try_from(record.count).ok() != Some(req.titles.len())
            || state.choice.is_some()
            || self.db.has_unaired(id).await?
        {
            return Err(Error::Invalid);
        }
        let remaining = match self.db.current_transfer(id).await? {
            Some(job) if job.id == download => self.manual_status(&req, &job).await?,
            None if download.is_empty() && self.waiting(req.titles[0].0, id).await? => 0,
            _ => return Err(Error::Invalid),
        };
        Ok((req, state, remaining))
    }

    pub(crate) async fn list_releases(
        &self,
        id: &str,
        download: &str,
    ) -> Result<(Vec<Release>, bool), Error> {
        let (req, state, _) = self.context(id, download).await?;
        let results = self.manual_results(id, &req, &state).await;
        let (ranked, _) = self
            .candidates(
                id,
                &req,
                &results.releases,
                &state,
                !download.is_empty(),
                true,
            )
            .await?
            .ok_or(Error::Invalid)?;
        let options = ranked
            .into_iter()
            .map(|(score, candidate)| Release {
                key: key(id, &candidate),
                current: !download.is_empty()
                    && state.current.as_ref() == Some(&fingerprint(&candidate)),
                quality: score.quality,
                outside_preset: !score.eligibility.within_preset
                    || (state.target_only && score.quality != req.quality),
                candidate,
            })
            .collect();
        Ok((options, results.timed_out || !results.errors.is_empty()))
    }

    pub(crate) async fn choose_release(
        &self,
        id: &str,
        download: &str,
        release: &str,
    ) -> Result<(), Error> {
        let (options, _) = self.list_releases(id, download).await?;
        if !options
            .iter()
            .any(|item| item.key == release && !item.current)
        {
            return Err(Error::Invalid);
        }

        let _work = self.enter(id)?;
        let _guard = self.dispatch.lock().await;
        let (_, mut state, remaining) = self.context(id, download).await?;
        state.choice = Some(Choice {
            key: release.to_owned(),
            transfer: (!download.is_empty()).then(|| download.to_owned()),
            remaining,
        });
        self.db
            .save_progress(id, &serde_json::to_string(&state)?)
            .await?;
        self.later(id, 0).await
    }
}
