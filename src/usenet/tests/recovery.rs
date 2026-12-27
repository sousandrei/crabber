use super::*;
use axum::{Router, routing::post};
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};

async fn open(path: &std::path::Path, url: &str) -> anyhow::Result<Manager> {
    let db = Arc::new(Database::open(path).await?);
    let mut registry = crate::metrics::registry();
    let mut scheduler = Scheduler::new(db.clone(), SchedulerMetrics::register(&mut registry));
    let metrics = crabber_http::Metrics::register(&mut registry);
    let settings = Settings {
        url: url.into(),
        key: "test".into(),
        complete: path.parent().unwrap().into(),
        remote: None,
    };
    Ok(
        Manager::register(db, Some(settings), &metrics, &mut scheduler)
            .await?
            .unwrap(),
    )
}

#[tokio::test]
async fn lost_response_recovers_once_then_tracks_pause_unpack_and_failure() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("db");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("http://{}", listener.local_addr()?);
    let calls = Arc::new(AtomicUsize::new(0));
    let sequence = calls.clone();
    let route = post(move |request: String| {
        let step = sequence.fetch_add(1, Ordering::SeqCst);
        async move {
            let client = "SABnzbd_nzo_42";
            let empty = json!({"queue":{"slots":[]}});
            let value = match step {
                0 => empty,
                1 => {
                    assert!(request.contains("addfile"));
                    return "lost reply".to_owned();
                }
                2 => {
                    let key = request
                        .split("search=")
                        .nth(1)
                        .unwrap()
                        .split('&')
                        .next()
                        .unwrap();
                    assert!(key.starts_with("crabber-Test-Series-S01-"));
                    json!({"queue":{"slots":[{"filename":key,"status":"Paused","nzo_id":client}]}})
                }
                3 => json!({"history":{"slots":[],"last_history_update":1}}),
                4 | 6 | 8 => {
                    assert!(request.contains("nzo_ids=SABnzbd_nzo_42"));
                    empty
                }
                5 => {
                    json!({"history":{"slots":[{"nzo_id":client,"status":"Extracting"}],"last_history_update":2}})
                }
                7 => {
                    assert!(request.contains("last_history_update=2"));
                    json!({"history":false})
                }
                9 => {
                    json!({"history":{"slots":[{"nzo_id":client,"status":"Failed","fail_message":"Aborted, cannot be completed - https://sabnzbd.org/not-complete"}],"last_history_update":3}})
                }
                _ => panic!("unexpected request"),
            };
            value.to_string()
        }
    });
    let server =
        tokio::spawn(axum::serve(listener, Router::new().route("/api", route)).into_future());
    let manager = open(&path, &url).await?;
    let first = episode(&manager.db).await?;
    let second = episode(&manager.db).await?;
    let wanted = BTreeMap::from([
        (
            Episode {
                season: 1,
                number: 1,
            },
            first,
        ),
        (
            Episode {
                season: 1,
                number: 2,
            },
            second,
        ),
    ]);
    assert!(matches!(
        manager
            .submit("Test: /Series?", vec![1], &Wanted::Episodes(&wanted), None)
            .await,
        Err(Error::Client(sabnzbd::Error::Invalid))
    ));
    let id = manager.db.nzb_ids().await?.pop().unwrap();
    manager.db.close().await;
    drop(manager);

    let manager = open(&path, &url).await?;
    let viewer = manager.observe(View::Title(second)).await?;
    for state in ["Paused", "Extracting", "Extracting", "Needs replacement"] {
        manager.refresh(&id).await?;
        let snapshot = viewer.snapshot();
        let p = snapshot.downloads[0].progress.as_ref().unwrap();
        assert_eq!(p.state, state);
        assert_eq!(p.needs_replacement, state == "Needs replacement");
    }
    assert_eq!(calls.load(Ordering::SeqCst), 10);
    assert!(matches!(
        manager.remove(&id, &[first]).await,
        Err(Error::Confirmation)
    ));
    assert!(!manager.db.wanted_without_transfer(first).await?);
    manager.remove(&id, &[second, first]).await?;
    assert!(manager.db.nzb_job(&id).await?.unwrap().removing);
    manager.db.close().await;
    server.abort();
    Ok(())
}

#[tokio::test]
async fn replacement_waits_for_space_and_cleanup_then_resubmits_once() -> anyhow::Result<()> {
    exercise_replacement(false).await
}

#[tokio::test]
async fn upgrade_keeps_playable_media_until_target_is_available() -> anyhow::Result<()> {
    exercise_replacement(true).await
}

async fn exercise_replacement(upgrade: bool) -> anyhow::Result<()> {
    use crate::acquisition::{
        self,
        tests::{request, source},
    };

    let dir = tempfile::tempdir()?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("http://{}", listener.local_addr()?);
    let submitted = Arc::new(AtomicUsize::new(0));
    let calls = submitted.clone();
    let removed = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let route = post(move |body: String| {
        let response = if body.contains("addfile") {
            calls.fetch_add(1, Ordering::SeqCst);
            json!({"status":true,"nzo_ids":["SABnzbd_nzo_43"]})
        } else if body.contains("name=delete") {
            assert!(body.contains("del_files=0"));
            removed.store(true, Ordering::SeqCst);
            json!({"status":true})
        } else if body.contains("mode=history") && removed.load(Ordering::SeqCst) {
            json!({"history":{"slots":[],"last_history_update":2}})
        } else if body.contains("mode=history") && upgrade {
            json!({"history":{"slots":[{"nzo_id":"SABnzbd_nzo_42","status":"Completed"}],"last_history_update":1}})
        } else if body.contains("mode=history") {
            json!({"history":{"slots":[{"nzo_id":"SABnzbd_nzo_42","status":"Failed","fail_message":"Repair failed"}],"last_history_update":1}})
        } else {
            json!({"queue":{"slots":[]}})
        };
        async move { response.to_string() }
    });
    let server =
        tokio::spawn(axum::serve(listener, Router::new().route("/api", route)).into_future());

    let client = open(&dir.path().join("db"), &url).await?;
    let db = client.db.clone();
    let title = episode(&db).await?;
    let mut registry = crate::metrics::registry();
    let mut scheduler = Scheduler::new(db.clone(), SchedulerMetrics::register(&mut registry));
    let metrics = crabber_http::Metrics::register(&mut registry);
    let data = b"<nzb><file><segments><segment bytes='10'>msg</segment></segments></file></nzb>";
    let (settings, _) = source("nzbgeek", data.to_vec(), "Fixture.S01E01.1080p.WEB-DL").await?;
    let manager = acquisition::Manager::register(
        db.clone(),
        settings,
        &metrics,
        &mut scheduler,
        None,
        Some(client.clone()),
    )
    .await?;

    let mut desired = request(&[title]);
    if upgrade {
        desired.availability = acquisition::Availability::Upgrade;
    }
    let id = manager.request(&desired).await?;
    assert!(db.reserve_nzb("old", &[selection(title)]).await?);
    let folder = dir.path().join("crabber-old");
    let video = folder.join("Fixture.S01E01.mkv");
    if upgrade {
        std::fs::create_dir(&folder)?;
        std::fs::write(&video, b"existing")?;
        let mut files = [selection(title)];
        client
            .storage
            .verify("crabber-old", folder.to_str().unwrap(), &mut files)?;
        db.update_nzb("old", "SABnzbd_nzo_42", "Completed", &files)
            .await?;
        db.save_progress(&id, r#"{"quality":"FullHd"}"#).await?;
        manager.reconcile(&id).await?;
        assert!(!db.nzb_job("old").await?.unwrap().removing);
        assert!(video.exists());
        db.save_progress(&id, r#"{"quality":"Hd"}"#).await?;
    } else {
        db.update_nzb("old", "SABnzbd_nzo_42", "Needs replacement", &[])
            .await?;
    }
    assert_eq!(db.reserve_space(&id, 100, 10, "{}", Some("old")).await?, 10);
    assert!(!db.nzb_job("old").await?.unwrap().removing);

    manager.reconcile(&id).await?;
    assert!(db.nzb_job("old").await?.unwrap().removing);
    assert_eq!(submitted.load(Ordering::SeqCst), 0);
    assert_eq!(video.exists(), upgrade);
    client.refresh("old").await?;
    assert!(!video.exists());
    assert!(db.wanted_without_transfer(title).await?);

    manager.reconcile(&id).await?;
    manager.reconcile(&id).await?;
    assert_eq!(submitted.load(Ordering::SeqCst), 1);
    assert_eq!(db.current_transfer(&id).await?.unwrap().state, "Queued");
    db.close().await;
    server.abort();
    Ok(())
}

#[tokio::test]
async fn split_season_survives_restart_and_episode_cancellation() -> anyhow::Result<()> {
    use crate::acquisition::{
        self,
        tests::{request, source},
    };
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("db");
    let (settings, _) = source("nzbgeek", vec![], "Fixture.S01E02.1080p.WEB-DL").await?;
    let client = open(&path, "http://127.0.0.1:1").await?;
    let db = client.db.clone();
    let ids = [episode(&db).await?, episode(&db).await?];
    let mut registry = crate::metrics::registry();
    let mut scheduler = Scheduler::new(db.clone(), SchedulerMetrics::register(&mut registry));
    let metrics = crabber_http::Metrics::register(&mut registry);
    let manager = acquisition::Manager::register(
        db.clone(),
        settings,
        &metrics,
        &mut scheduler,
        None,
        Some(client),
    )
    .await?;

    let id = manager.request(&request(&ids)).await?;
    manager.reconcile(&id).await?;
    let children = manager.status(&id).await?.unwrap().episodes;
    assert_eq!(children.len(), 2);
    assert_eq!(db.request_for(ids[1]).await?.as_ref(), Some(&children[&2]));
    assert!(manager.cancel(&children[&1]).await?);
    db.close().await;

    let client = open(&path, "http://127.0.0.1:1").await?;
    let db = client.db.clone();
    let mut scheduler = Scheduler::new(
        db.clone(),
        SchedulerMetrics::register(&mut crate::metrics::registry()),
    );
    let manager = acquisition::Manager::register(
        db.clone(),
        crate::indexers::Settings::default(),
        &metrics,
        &mut scheduler,
        None,
        Some(client),
    )
    .await?;
    manager.reconcile(&id).await?;
    assert_eq!(manager.status(&id).await?.unwrap().episodes.len(), 1);
    assert!(db.request_for(ids[0]).await?.is_none());
    assert!(db.wanted_without_transfer(ids[1]).await?);
    assert!(manager.cancel(&id).await?);
    assert!(manager.status(&id).await?.is_none());
    assert!(!db.wanted_without_transfer(ids[1]).await?);
    db.close().await;
    Ok(())
}
