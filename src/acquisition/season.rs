use super::{Error, Manager, Progress, Request, rank};
use crate::indexers::Candidate;

impl Manager {
    pub(super) async fn group_status(
        &self,
        mut state: Progress,
    ) -> Result<Option<Progress>, Error> {
        let mut active = std::collections::BTreeMap::new();
        for (number, child) in state.episodes {
            if self
                .db
                .acquisition(&child)
                .await?
                .is_some_and(|r| r.count > 0)
            {
                active.insert(number, child);
            }
        }
        state.episodes = active;
        Ok((!state.episodes.is_empty()).then_some(state))
    }

    pub(super) async fn prune_group(&self, id: &str, state: Progress) -> Result<(), Error> {
        if let Some(active) = self.group_status(state).await? {
            for child in active.episodes.values() {
                self.jobs.enqueue(child).await?;
            }
        } else {
            self.db.forget_request(id).await?;
        }
        Ok(())
    }

    /// Keep a pack as one selection until a separately available episode is found.
    pub(super) async fn split_available(
        &self,
        id: &str,
        req: &Request,
        releases: &[Candidate],
        attempt: u8,
    ) -> Result<bool, Error> {
        self.split_episodes(id, req, Some(releases), attempt).await
    }

    // Existing library episodes cannot be replaced by a season pack.
    pub(super) async fn split_episodes(
        &self,
        id: &str,
        req: &Request,
        candidates: Option<&[Candidate]>,
        attempt: u8,
    ) -> Result<bool, Error> {
        let mut children = Vec::new();
        let mut group = Progress::default();
        let mut available = candidates.is_none();
        // Rotate a single scoped probe per retry instead of searching every episode.
        let probe = usize::from(attempt) % req.titles.len();
        let mut sample = None;
        for &(title, number) in &req.titles {
            let number = number.ok_or(Error::Invalid)?;
            let child = Request {
                query: znab::Query {
                    episode: Some(number),
                    ..req.query.clone()
                },
                titles: vec![(title, Some(number))],
                ..req.clone()
            };
            if children.len() == probe {
                sample = Some(child.clone());
            }
            if !available {
                available = rank::has_episode(&child, candidates.unwrap_or_default());
            }
            let key = uuid::Uuid::now_v7().to_string();
            group.episodes.insert(number, key.clone());
            children.push((title, key, serde_json::to_string(&child)?));
        }
        if !available {
            // Some providers only return episodes when the query includes an episode number.
            let first = sample.ok_or(Error::Invalid)?;
            let found = self
                .indexers
                .search(first.query.clone(), &self.protocols())
                .await;
            if !rank::has_episode(&first, &found.releases) {
                return Ok(false);
            }
        }

        let _guard = self.dispatch.lock().await;
        if self
            .db
            .split_season(id, &serde_json::to_string(&group)?, &children)
            .await?
        {
            for (_, key, _) in children {
                self.jobs.enqueue(&key).await?;
            }
        }
        Ok(true)
    }
}
