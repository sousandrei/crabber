use std::{future::pending, time::Duration};

use time::OffsetDateTime;
use tokio::{
    sync::oneshot,
    task::{Id, JoinError},
    time::{Instant, sleep},
};
use tracing::Instrument;

use super::{Job, Scheduler};

const CONCURRENCY: usize = 4;
const RECOVERY_DELAY: Duration = Duration::from_secs(5);

type Completion = Result<(Id, anyhow::Result<()>), JoinError>;

impl Scheduler {
    pub(crate) async fn run(mut self, mut stop: oneshot::Receiver<()>) {
        loop {
            let next = tokio::select! {
                biased;
                _ = &mut stop => break,
                next = self.next() => next,
            };

            tokio::select! {
                biased;
                _ = &mut stop => break,
                Some(result) = self.workers.join_next_with_id(), if !self.workers.is_empty() => self.complete(result).await,
                () = self.changed.notified() => {},
                ready = wait(next.as_ref(), &self.database) => {
                    if ready && let Some(job) = next {
                        self.start(job);
                    }
                }
            }
        }

        while let Some(result) = self.workers.join_next_with_id().await {
            self.complete(result).await;
        }
    }

    async fn next(&self) -> Option<Job> {
        if self.running.len() == CONCURRENCY {
            return None;
        }

        // Running rows stay durable until completion. Look past at most one row per worker.
        let limit = i64::try_from(self.running.len() + 1).unwrap();
        loop {
            match self.database.upcoming_jobs(limit).await {
                Ok(jobs) => {
                    return jobs.into_iter().find(|job| {
                        !self
                            .running
                            .values()
                            .any(|other| other.kind == job.kind && other.scope == job.scope)
                    });
                }
                Err(error) => tracing::error!(%error, "cannot load scheduled jobs"),
            }
            sleep(RECOVERY_DELAY).await;
        }
    }

    fn start(&mut self, job: Job) {
        let handler = self.handlers.get(job.kind.as_str()).cloned();
        let scope = job.scope.clone();
        let duration = self.metrics.duration.clone();

        // Scope can contain provider queries. Correlate runs by revision instead.
        let span = tracing::info_span!("job", kind = job.kind, revision = job.revision);
        let worker = self.workers.spawn(
            async move {
                tracing::debug!("job started");
                let start = Instant::now();
                let handler = handler.ok_or_else(|| anyhow::anyhow!("unregistered job handler"))?;
                let result = handler(scope).await;
                let elapsed = start.elapsed();
                duration.observe(elapsed.as_secs_f64());
                tracing::debug!(
                    elapsed_ms = elapsed.as_millis(),
                    success = result.is_ok(),
                    "job finished"
                );
                result
            }
            .instrument(span),
        );

        self.running.insert(worker.id(), job);
        self.metrics.active.inc();
    }

    async fn complete(&mut self, result: Completion) {
        let (id, outcome) = result.unwrap_or_else(|error| (error.id(), Err(error.into())));
        let job = self
            .running
            .remove(&id)
            .expect("worker has a registered job");
        self.metrics.active.dec();

        if let Err(error) = &outcome {
            self.metrics.failures.inc();
            tracing::warn!(kind = job.kind, revision=job.revision, retry_seconds=backoff(job.failures), %error, "scheduled job failed, retrying");
        } else {
            if job.failures > 0 {
                tracing::info!(
                    kind = job.kind,
                    revision = job.revision,
                    failures = job.failures,
                    "scheduled job recovered"
                );
            }
            self.metrics.completed.inc();
        }

        // Retry the acknowledgement without repeating side effects during a database outage.
        loop {
            let now = OffsetDateTime::now_utc().unix_timestamp();
            let saved = if outcome.is_ok() {
                let next = job
                    .interval_seconds
                    .map(|period| next_deadline(job.scheduled_at, period, now));
                self.database.finish_job(job.revision, next).await
            } else {
                self.database
                    .retry_job(job.revision, now + backoff(job.failures))
                    .await
            };

            match saved {
                Ok(()) => return,
                Err(error) => tracing::error!(%error, "cannot persist job outcome"),
            }
            sleep(RECOVERY_DELAY).await;
        }
    }
}

async fn wait(next: Option<&Job>, database: &super::Database) -> bool {
    let Some(job) = next else {
        return pending().await;
    };

    let Ok(deadline) = OffsetDateTime::from_unix_timestamp(job.next_run) else {
        tracing::error!(kind = job.kind, "invalid scheduled deadline");
        sleep(RECOVERY_DELAY).await;
        return false;
    };
    if let Ok(delay) = Duration::try_from(deadline - OffsetDateTime::now_utc()) {
        sleep(delay).await;
    }

    if database.available().await {
        return deadline <= OffsetDateTime::now_utc();
    }

    tracing::error!("database or media storage unavailable, pausing scheduled work");
    sleep(RECOVERY_DELAY).await;
    false
}

// Skip missed intervals without shifting the original cadence after retries.
fn next_deadline(first: i64, period: i64, now: i64) -> i64 {
    first + ((now - first).max(0) / period + 1) * period
}

fn backoff(failures: i64) -> i64 {
    (5_i64 << failures.clamp(0, 6)).min(300)
}

#[test]
fn retries_are_bounded_and_do_not_shift_recurring_deadlines() {
    assert_eq!([0, 1, 5, 6, 100].map(backoff), [5, 10, 160, 300, 300]);
    assert_eq!(next_deadline(10, 20, 10), 30);
    assert_eq!(next_deadline(10, 20, 75), 90);
}
