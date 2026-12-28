use super::{Candidate, Indexers, Provider, Results};
use std::{sync::Arc, time::Duration};
use tokio::{
    task::JoinSet,
    time::{Instant, timeout_at},
};
use znab::{Protocol, Query, Release};

pub(super) const SOLVER_TIMEOUT: Duration = Duration::from_secs(75);
const DIRECT_WINDOW: Duration = Duration::from_secs(5);

type Searches = JoinSet<(Arc<Provider>, Result<Arc<Vec<Release>>, znab::Error>)>;

fn normalize(mut query: Query) -> Query {
    query.title = query
        .title
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    query
}

impl Indexers {
    pub async fn search(&self, query: Query, enabled: &[Protocol]) -> Results {
        self.search_until(query, enabled, |_| false).await
    }

    pub(crate) async fn search_until(
        &self,
        query: Query,
        enabled: &[Protocol],
        enough: impl FnOnce(&[Candidate]) -> bool,
    ) -> Results {
        let query = normalize(query);
        let mut direct = Searches::new();
        let mut solver = Searches::new();
        let start = Instant::now();

        for provider in self
            .registry
            .read()
            .await
            .active
            .values()
            .filter(|p| enabled.contains(&p.protocol))
        {
            let tasks = if provider.uses_solver() {
                &mut solver
            } else {
                &mut direct
            };
            let source = provider.clone();
            let query = query.clone();
            tasks.spawn(async move {
                let result = source.search(query).await;
                (source, result)
            });
        }

        let mut results = Results::default();
        results.collect(&mut direct, start + DIRECT_WINDOW).await;

        // Both groups started together. Only wait longer when the fast sources
        // couldn't offer a matching release.
        if !solver.is_empty() {
            let window = if enough(&results.releases) {
                DIRECT_WINDOW
            } else {
                SOLVER_TIMEOUT
            };
            results.collect(&mut solver, start + window).await;
        }
        tracing::info!(
            results = results.releases.len(),
            failed = results.errors.len(),
            timed_out = results.timed_out,
            elapsed_ms = start.elapsed().as_millis(),
            "indexer search complete"
        );
        results
    }

    pub(crate) async fn refresh_query(&self, query: Query) {
        let mut query = normalize(query);
        let providers: Vec<_> = self
            .registry
            .read()
            .await
            .active
            .values()
            .cloned()
            .collect();
        loop {
            for source in &providers {
                source.invalidate(&query).await;
            }
            // Episode searches also consult the season when the exact query misses.
            if query.episode.take().is_none() {
                break;
            }
        }
    }
}

impl Results {
    async fn collect(&mut self, tasks: &mut Searches, deadline: Instant) {
        while !tasks.is_empty() {
            match timeout_at(deadline, tasks.join_next()).await {
                Ok(Some(Ok((provider, Ok(list))))) => {
                    tracing::debug!(
                        indexer = provider.id,
                        results = list.len(),
                        "indexer returned candidates"
                    );
                    self.releases
                        .extend(list.iter().cloned().map(|release| Candidate {
                            provider: provider.clone(),
                            release,
                        }));
                }
                Ok(Some(Ok((provider, Err(error))))) => {
                    tracing::warn!(indexer = provider.id, ?error, "indexer search failed");
                    self.errors.insert(provider.id.clone(), error);
                }
                _ => {
                    self.timed_out = true;
                    tasks.detach_all();
                    break;
                }
            }
        }
    }
}
