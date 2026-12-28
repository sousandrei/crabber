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

#[tokio::test]
async fn manual_selection_is_scoped_and_consumed_after_one_attempt() -> anyhow::Result<()> {
    use crate::media::{Audience, Item, MediaKind, Title};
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

    let id = MediaId::generate();
    let req = request(&[id]);
    manager
        .db
        .resolve_or_insert(&Title {
            item: Item::Media(id, MediaKind::Movie),
            audience: Audience::General,
            anime: false,
            metadata: crate::media::Metadata {
                title: "Fixture".into(),
                ..Default::default()
            },
            external_ids: std::collections::BTreeSet::new(),
        })
        .await?;
    manager
        .db
        .request_media("manual", &serde_json::to_string(&req)?, &[id])
        .await?;
    manager.later("manual", 300).await?;
    let (items, _) = manager.list_releases("manual", "").await?;
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert_eq!(items.len(), 1);
    let key = &items[0].key;
    assert!(
        manager
            .choose_release("manual", "stale", key)
            .await
            .is_err()
    );
    assert!(
        manager
            .choose_release("manual", "", "unknown")
            .await
            .is_err()
    );
    manager.choose_release("manual", "", key).await?;

    let saved = manager.db.acquisition("manual").await?.unwrap().progress;
    assert!(!saved.contains("http"));
    let state: Progress = serde_json::from_str(&saved)?;
    assert_eq!(state.choice.as_ref().unwrap().key, *key);
    assert!(
        manager
            .manual_results("other", &req, &state)
            .await
            .releases
            .is_empty()
    );
    let retired = state.selected(
        Some("Manually replaced"),
        fingerprint(&items[0].candidate),
        req.quality,
    );
    assert_eq!(
        manager
            .manual_results("manual", &req, &retired)
            .await
            .releases
            .len(),
        1
    );
    assert!(
        retired
            .selected(None, fingerprint(&items[0].candidate), req.quality)
            .choice
            .is_none()
    );

    // The local SAB fixture is offline. Resume automatic retries without a pin.
    manager.reconcile("manual").await?;
    let after: Progress =
        serde_json::from_str(&manager.db.acquisition("manual").await?.unwrap().progress)?;
    assert!(after.choice.is_none());
    assert_eq!(after.unavailable_matches, 1);
    Ok(())
}
