use std::{future::pending, time::Duration};

use anyhow::Result;
use tokio::{
    sync::{mpsc, oneshot},
    time::timeout,
};

use super::*;

fn scheduler(db: &Arc<Database>) -> Scheduler {
    Scheduler::new(
        db.clone(),
        SchedulerMetrics::register(&mut crate::metrics::registry()),
    )
}

async fn received(rx: &mut mpsc::Receiver<String>) -> String {
    timeout(Duration::from_secs(5), rx.recv())
        .await
        .unwrap()
        .unwrap()
}

#[tokio::test]
async fn new_work_wakes_the_runner_and_different_kinds_share_a_scope() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Arc::new(Database::open(&dir.path().join("jobs.db")).await?);
    let mut runner = scheduler(&db);
    let (tx, mut rx) = mpsc::channel(4);
    let (stop, stopping) = oneshot::channel();

    let slow = scheduler_handler(&mut runner, "slow", tx.clone());
    let fast = scheduler_handler(&mut runner, "fast", tx);
    let now = OffsetDateTime::now_utc();
    let later = now + time::Duration::DAY;
    slow.schedule("movie", now, None).await?;
    fast.schedule("movie", later, None).await?;

    let task = tokio::spawn(runner.run(stopping));
    assert_eq!(received(&mut rx).await, "slow/movie");
    fast.schedule("movie", now, None).await?;
    assert_eq!(received(&mut rx).await, "fast/movie");

    stop.send(()).unwrap();
    task.await?;
    assert!(db.upcoming_jobs(2).await?.is_empty());
    db.close().await;
    Ok(())
}

fn scheduler_handler(runner: &mut Scheduler, kind: &'static str, tx: mpsc::Sender<String>) -> Jobs {
    runner.register(kind, move |scope| {
        let tx = tx.clone();
        async move {
            tx.send(format!("{kind}/{scope}")).await?;
            Ok(())
        }
    })
}

#[tokio::test]
async fn interrupted_work_is_replayed_after_reopening_sqlite() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("jobs.db");
    let db = Arc::new(Database::open(&path).await?);
    let mut runner = scheduler(&db);
    let (tx, mut rx) = mpsc::channel(1);
    let (_stop, stopping) = oneshot::channel();
    let jobs = runner.register("check", move |scope| {
        let tx = tx.clone();
        async move {
            tx.send(scope).await?;
            pending().await
        }
    });
    jobs.schedule("episode", OffsetDateTime::now_utc(), None)
        .await?;

    let task = tokio::spawn(runner.run(stopping));
    assert_eq!(received(&mut rx).await, "episode");
    task.abort();
    assert!(task.await.unwrap_err().is_cancelled());
    db.close().await;

    let db = Arc::new(Database::open(&path).await?);
    let mut runner = scheduler(&db);
    let (tx, mut rx) = mpsc::channel(1);
    scheduler_handler(&mut runner, "check", tx);
    let (stop, stopping) = oneshot::channel();
    let task = tokio::spawn(runner.run(stopping));
    assert_eq!(received(&mut rx).await, "check/episode");
    stop.send(()).unwrap();
    task.await?;
    assert!(db.upcoming_jobs(1).await?.is_empty());
    db.close().await;
    Ok(())
}

#[tokio::test]
async fn failed_recurring_work_preserves_retry_and_anchor_on_startup() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Arc::new(Database::open(&dir.path().join("jobs.db")).await?);
    let mut runner = scheduler(&db);
    let (tx, mut rx) = mpsc::channel(1);
    let jobs = runner.register("retry", move |scope| {
        let tx = tx.clone();
        async move {
            tx.send(scope).await?;
            anyhow::bail!("temporary failure")
        }
    });
    let first = OffsetDateTime::now_utc() - time::Duration::DAY;
    let interval = NonZeroU32::new(3600).unwrap();
    jobs.ensure_recurring("a", first, interval).await?;

    let (stop, stopping) = oneshot::channel();
    let task = tokio::spawn(runner.run(stopping));
    assert_eq!(received(&mut rx).await, "a");
    stop.send(()).unwrap();
    task.await?;

    jobs.ensure_recurring("a", OffsetDateTime::now_utc(), interval)
        .await?;
    let row = db.upcoming_jobs(1).await?.pop().unwrap();
    assert_eq!(row.failures, 1);
    assert_eq!(row.scheduled_at, first.unix_timestamp());
    assert!(row.next_run >= first.unix_timestamp() + 86_405);
    db.close().await;
    Ok(())
}

#[tokio::test]
async fn late_completion_cannot_erase_or_delay_a_replacement() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Arc::new(Database::open(&dir.path().join("jobs.db")).await?);
    let mut runner = scheduler(&db);
    let jobs = runner.register("check", |_| async { Ok(()) });
    let now = OffsetDateTime::now_utc();

    jobs.schedule("a", now, None).await?;
    let old = db.upcoming_jobs(1).await?.pop().unwrap();
    jobs.cancel("a").await?;
    assert!(db.upcoming_jobs(1).await?.is_empty());
    jobs.schedule("a", now, None).await?;

    db.retry_job(old.revision, 123).await?;
    db.finish_job(old.revision, None).await?;
    let new = db.upcoming_jobs(1).await?.pop().unwrap();
    assert_ne!(old.revision, new.revision);
    assert_eq!(new.failures, 0);
    assert_eq!(new.next_run, now.unix_timestamp());
    db.close().await;
    Ok(())
}

#[tokio::test]
async fn busy_scope_does_not_block_other_jobs_or_overlap_its_replacement() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Arc::new(Database::open(&dir.path().join("jobs.db")).await?);
    let mut runner = scheduler(&db);
    let (tx, mut rx) = mpsc::channel(4);
    let release = Arc::new(Notify::new());
    let gate = release.clone();
    let jobs = runner.register("update", move |scope| {
        let tx = tx.clone();
        let gate = gate.clone();
        async move {
            tx.send(scope.clone()).await?;
            if scope == "busy" {
                gate.notified().await;
            }
            Ok(())
        }
    });

    let now = OffsetDateTime::now_utc();
    let (stop, stopping) = oneshot::channel();
    jobs.schedule("busy", now, None).await?;
    let task = tokio::spawn(runner.run(stopping));
    assert_eq!(received(&mut rx).await, "busy");

    jobs.schedule("busy", now, None).await?;
    jobs.schedule("other", now, None).await?;
    assert_eq!(received(&mut rx).await, "other");

    jobs.cancel("busy").await?;
    stop.send(()).unwrap();
    release.notify_one();
    timeout(Duration::from_secs(5), task).await??;
    assert!(db.upcoming_jobs(2).await?.is_empty());
    db.close().await;
    Ok(())
}
