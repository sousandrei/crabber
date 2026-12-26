mod metrics;
mod runner;
#[cfg(test)]
mod tests;

use std::{collections::HashMap, num::NonZeroU32, pin::Pin, sync::Arc};

use time::OffsetDateTime;
use tokio::{
    sync::Notify,
    task::{Id, JoinSet},
};

use crate::database::{Database, jobs::Job};
pub(crate) use metrics::SchedulerMetrics;

type Handler =
    Arc<dyn Fn(String) -> Pin<Box<dyn Future<Output = anyhow::Result<()>> + Send>> + Send + Sync>;

pub(crate) struct Scheduler {
    database: Arc<Database>,
    changed: Arc<Notify>,
    handlers: HashMap<&'static str, Handler>,
    workers: JoinSet<anyhow::Result<()>>,
    running: HashMap<Id, Job>,
    metrics: SchedulerMetrics,
}

impl Scheduler {
    pub(crate) fn new(database: Arc<Database>, metrics: SchedulerMetrics) -> Self {
        Self {
            changed: database.jobs_changed.clone(),
            database,
            metrics,
            handlers: HashMap::new(),
            workers: JoinSet::new(),
            running: HashMap::new(),
        }
    }

    /// Handlers must tolerate replay after a crash before completion was recorded.
    pub(crate) fn register<F, Fut>(&mut self, kind: &'static str, handler: F) -> Jobs
    where
        F: Fn(String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = anyhow::Result<()>> + Send + 'static,
    {
        let handler: Handler = Arc::new(move |scope| Box::pin(handler(scope)));
        assert!(
            self.handlers.insert(kind, handler).is_none(),
            "duplicate job handler {kind}"
        );

        self.jobs(kind)
    }

    /// Wake the runner after a job is saved outside its own workers.
    pub(crate) fn notifier(&self) -> Arc<Notify> {
        self.changed.clone()
    }

    pub(crate) fn jobs(&self, kind: &'static str) -> Jobs {
        Jobs {
            kind,
            database: self.database.clone(),
            changed: self.changed.clone(),
        }
    }
}

/// A module schedules its own work by stable scope, such as a media ID.
#[derive(Clone)]
pub struct Jobs {
    kind: &'static str,
    database: Arc<Database>,
    changed: Arc<Notify>,
}

impl Jobs {
    /// Keep a pending refresh's revision and retry deadline when another view opens.
    pub(crate) async fn enqueue(&self, scope: &str) -> sqlx::Result<()> {
        self.save(scope, OffsetDateTime::now_utc(), None, false)
            .await
    }

    /// Register a recurring default without resetting persisted progress on startup.
    pub(crate) async fn ensure_recurring(
        &self,
        scope: &str,
        first: OffsetDateTime,
        seconds: NonZeroU32,
    ) -> sqlx::Result<()> {
        self.save(scope, first, Some(seconds), false).await
    }

    /// Schedule or replace work. Pass the current time to run immediately.
    ///
    /// # Errors
    /// Returns the database error if the schedule could not be saved.
    pub async fn schedule(
        &self,
        scope: &str,
        at: OffsetDateTime,
        interval_seconds: Option<NonZeroU32>,
    ) -> sqlx::Result<()> {
        self.save(scope, at, interval_seconds, true).await
    }

    async fn save(
        &self,
        scope: &str,
        at: OffsetDateTime,
        interval: Option<NonZeroU32>,
        replace: bool,
    ) -> sqlx::Result<()> {
        let seconds = interval.map(|n| i64::from(n.get()));
        self.database
            .schedule_job(self.kind, scope, at.unix_timestamp(), seconds, replace)
            .await?;
        self.changed.notify_one();
        Ok(())
    }

    /// Cancel future runs. Already dispatched work can finish.
    ///
    /// # Errors
    /// Returns the database error if cancellation could not be saved.
    pub async fn cancel(&self, scope: &str) -> sqlx::Result<()> {
        self.database.cancel_job(self.kind, scope).await?;
        self.changed.notify_one();
        Ok(())
    }
}
