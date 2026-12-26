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
                    assert!(key.starts_with("crabber-"));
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
                    json!({"history":{"slots":[{"nzo_id":client,"status":"Failed","fail_message":"Not enough repair blocks"}],"last_history_update":3}})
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
        manager.submit(vec![1], &Wanted::Episodes(&wanted)).await,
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
