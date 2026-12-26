use std::sync::atomic::{AtomicUsize, Ordering};

use axum::{Router, routing::get};
use qbittorrent::{Changes, Credentials};
use serde_json::json;

use super::*;
use crate::scheduler::SchedulerMetrics;

fn state_with_transfer(title: MediaId) -> State {
    let mut state = State::default();
    let job = Job {
        id: "job".into(),
        hash: "a".into(),
        stage: Stage::Managed,
        incomplete: "/tmp/job".into(),
        completed: "/done".into(),
    };
    state.transfers.insert(
        job.hash.clone(),
        Transfer {
            job,
            titles: vec![title],
            progress: None,
        },
    );
    state
}

fn baseline() -> serde_json::Value {
    json!({"rid":1,"full_update":true,"torrents":{
        "a":{"state":"downloading","amount_left":10,"size":20,"progress":0.5,
            "dlspeed":1,"eta":10,"tags":"crabber","save_path":"/done",
            "download_path":"/tmp/job","auto_tmm":false},
        "foreign":{"tags":"crabber"}
    }})
}

fn delta(patch: &serde_json::Value) -> Changes {
    serde_json::from_value(json!({"rid":2,"torrents":{"a":patch}})).unwrap()
}

#[test]
fn fastest_interested_view_controls_the_shared_interval_until_completion() {
    let id = MediaId::generate();
    let mut state = state_with_transfer(id);
    state
        .apply(&serde_json::from_value(baseline()).unwrap())
        .unwrap();
    assert_eq!(state.interval(), Some(30));

    let unrelated = Arc::new(View::Title(MediaId::generate()));
    assert!(!state.open(&unrelated));
    state.apply(&delta(&json!({"state":"stalledDL"}))).unwrap();
    assert_eq!(state.interval(), Some(60));

    let first = Arc::new(View::Title(id));
    let second = Arc::new(View::Title(id));
    assert!(state.open(&first));
    assert!(!state.open(&second));
    drop(first);
    assert_eq!(state.interval(), Some(2));

    let downloads = Arc::new(View::Downloads);
    assert!(state.open(&downloads));
    assert_eq!(state.interval(), Some(1));
    drop(downloads);
    assert_eq!(state.interval(), Some(2));
    drop(second);
    assert_eq!(state.interval(), Some(60));

    state
        .apply(&delta(
            &json!({"state":"stalledUP","amount_left":0,"progress":1}),
        ))
        .unwrap();
    assert!(!state.open(&Arc::new(View::Downloads)));
    assert_eq!(state.interval(), None);
}

#[test]
fn only_owned_paths_are_visible_and_losing_a_tag_schedules_one_repair() {
    let mut state = state_with_transfer(MediaId::generate());
    state
        .apply(&serde_json::from_value(baseline()).unwrap())
        .unwrap();
    assert_eq!(state.transfers.len(), 1);
    assert_eq!(state.apply(&delta(&json!({"tags":"user"}))).unwrap(), ["a"]);
    assert_eq!(
        state.apply(&delta(&json!({"dlspeed":22}))).unwrap(),
        Vec::<String>::new()
    );

    assert!(state.apply(&delta(&json!({"progress":1.5}))).is_err());
    assert_eq!(state.transfers["a"].progress.as_ref().unwrap().dlspeed, 22);
    state
        .apply(&delta(&json!({"download_path":"/someone/else"})))
        .unwrap();
    assert!(state.transfers.is_empty());
    assert_eq!(state.interval(), None);
}

#[tokio::test]
async fn outage_marks_progress_unknown_and_views_preserve_the_retry() -> anyhow::Result<()> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("http://{}", listener.local_addr()?);
    let count = Arc::new(AtomicUsize::new(0));
    let calls = count.clone();
    let routes = Router::new().route(
        "/api/v2/sync/maindata",
        get(move |uri: axum::http::Uri| async move {
            if calls.fetch_add(1, Ordering::SeqCst) == 1 {
                assert_eq!(uri.query(), Some("rid=1"));
                return "offline".to_owned();
            }
            assert_eq!(uri.query(), Some("rid=0"));
            baseline().to_string()
        }),
    );
    tokio::spawn(axum::serve(listener, routes).into_future());
    let metrics = crabber_http::Metrics::register(&mut crate::metrics::registry());
    let client = Client::new(&url, Credentials::ApiKey("fixture".into()), &metrics)?;

    let dir = tempfile::tempdir()?;
    let db = Arc::new(Database::open(&dir.path().join("db")).await?);
    let mut scheduler = Scheduler::new(
        db.clone(),
        SchedulerMetrics::register(&mut crate::metrics::registry()),
    );
    let ownership = scheduler.jobs("test");
    let tracker = Tracker::register(&mut scheduler, Some(client.clone()), ownership.clone());
    tracker.refresh(&client, &ownership).await?;
    assert_eq!(count.load(Ordering::SeqCst), 0);

    let id = MediaId::generate();
    *tracker.state.lock().await = state_with_transfer(id);
    tracker.refresh(&client, &ownership).await?;
    let viewer = tracker.open(View::Downloads).await?;
    assert_eq!(viewer.snapshot().await.unwrap().len(), 1);
    assert!(tracker.refresh(&client, &ownership).await.is_err());
    assert!(viewer.snapshot().await.is_none());

    let revision = db.upcoming_jobs(1).await?[0].revision;
    let title = tracker.open(View::Title(id)).await?;
    assert_eq!(db.upcoming_jobs(1).await?[0].revision, revision);
    tracker.refresh(&client, &ownership).await?;
    assert_eq!(title.snapshot().await.unwrap().len(), 1);

    drop(viewer);
    drop(title);
    tracker.refresh(&client, &ownership).await?;
    assert_eq!(count.load(Ordering::SeqCst), 3);
    db.close().await;
    Ok(())
}
