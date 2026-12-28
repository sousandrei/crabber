use super::{Manager, Progress, fingerprint, rank};
use crate::{
    Database,
    acquisition::tests::{request, source},
    media::MediaId,
    scheduler::{Scheduler, SchedulerMetrics},
    usenet,
};
use std::sync::{Arc, atomic::Ordering};

#[tokio::test]
async fn current_or_failed_episode_does_not_block_the_season_query() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Arc::new(Database::open(&dir.path().join("db")).await?);
    let mut registry = crate::metrics::registry();
    let mut scheduler = Scheduler::new(db.clone(), SchedulerMetrics::register(&mut registry));
    let metrics = crabber_http::Metrics::register(&mut registry);
    let settings = serde_json::from_value(serde_json::json!({
        "url":"http://127.0.0.1:1", "key":"local", "complete":dir.path()
    }))?;
    let client =
        usenet::Manager::register(db.clone(), Some(settings), &metrics, &mut scheduler).await?;
    let (config, calls) = source("nzbgeek", vec![], "Fixture.S01E01.1080p.WEB-DL").await?;
    let manager = Manager::register(db, config, &metrics, &mut scheduler, None, client).await?;

    let req = request(&[MediaId::generate()]);
    let mut state = Progress::default();
    let first = manager.search(&req, &state, false).await;
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    let matches = rank::rank(&req, first.releases, &[], &[]);
    state.current = Some(fingerprint(&matches[0].1));

    let replacement = manager.search(&req, &state, true).await;
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert!(!rank::has_episode(&req, &replacement.releases));

    // An externally removed transfer can acquire the same release again.
    let missing = manager.search(&req, &state, false).await;
    assert!(rank::has_episode(&req, &missing.releases));
    state.failed.push(state.current.take().unwrap());
    let failed = manager.search(&req, &state, false).await;
    assert!(!rank::has_episode(&req, &failed.releases));
    Ok(())
}
