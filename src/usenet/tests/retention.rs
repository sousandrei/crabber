use super::*;
use crate::{configuration::Retention, library::Library, media::TitleId};
use axum::routing::get;
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};

async fn server(db: &Database, state: Arc<AtomicUsize>) -> anyhow::Result<String> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("http://{}/jf", listener.local_addr()?);
    let status = state.clone();
    let routes = crate::library::tests::account_fixture(db, Arc::default())
        .await?
        .route("/jf/Users", get(|| async { r#"[{"Id":"tv"}]"# }))
        .route(
            "/jf/Sessions",
            get(move || {
                let playing = state.load(Ordering::SeqCst) == 2;
                async move {
                    if playing {
                        r#"[{"NowPlayingItem":{"Id":"2"}}]"#
                    } else {
                        "[]"
                    }
                }
            }),
        )
        .route(
            "/jf/Items",
            get(move |uri: axum::http::Uri| {
                let mode = status.load(Ordering::SeqCst);
                async move {
                    if mode == 0 {
                        return "{}".to_owned();
                    }
                    let requester = uri.query().is_some_and(|q| q.contains("userId=requester"));
                    let date = if mode == 4 {
                        let now = time::OffsetDateTime::now_utc();
                        format!(
                            "{}T{:02}:{:02}:{:02}Z",
                            now.date(),
                            now.hour(),
                            now.minute(),
                            now.second()
                        )
                    } else {
                        "2024-01-03T00:00:00Z".to_owned()
                    };

                    let items: Vec<_> = (1..=2)
                        .map(|id| {
                            let played = (id == 1 || mode != 1) && (mode != 4 || requester);
                            json!({
                                "Id": id.to_string(),
                                "Path": format!("/library/crabber-abc/Show.S01E0{id}.mkv"),
                                "UserData": {"Played":played,"LastPlayedDate":date}
                            })
                        })
                        .collect();
                    json!({"TotalRecordCount":2,"Items":items}).to_string()
                }
            }),
        );
    tokio::spawn(axum::serve(listener, routes).into_future());
    Ok(url)
}

async fn fixture(
    db: &Arc<Database>,
    root: &std::path::Path,
    url: &str,
    ids: [MediaId; 2],
) -> anyhow::Result<Arc<crate::acquisition::Manager>> {
    let mut registry = crate::metrics::registry();
    let mut scheduler = Scheduler::new(db.clone(), SchedulerMetrics::register(&mut registry));
    let metrics = crabber_http::Metrics::register(&mut registry);
    let settings =
        serde_json::from_value(json!({"url":url,"paths":{"local":root,"remote":"/library"}}))?;
    Library::register(
        db,
        Some(settings),
        Some(root.into()),
        &metrics,
        &mut scheduler,
    )
    .await?;
    let config = Settings {
        url: "http://127.0.0.1:1".into(),
        key: "test".into(),
        complete: root.into(),
        remote: Some("/library".into()),
    };
    let client = Manager::register(db.clone(), Some(config), &metrics, &mut scheduler)
        .await?
        .unwrap();
    let mut files = ids.map(selection);
    files[1].episode = Some(2);
    let folder = root.join("crabber-abc");
    std::fs::create_dir(&folder)?;
    for (n, id) in [1, 2].into_iter().zip(ids) {
        std::fs::write(folder.join(format!("Show.S01E0{n}.mkv")), b"small")?;
        db.match_jellyfin(TitleId::Media(id), &n.to_string())
            .await?;
    }
    db.request_media("request", "{}", &ids).await?;
    db.reserve_nzb("abc", &files).await?;
    client
        .storage
        .verify("crabber-abc", "/library/crabber-abc", &mut files)?;
    db.update_nzb("abc", "remote", "Completed", &files).await?;
    Ok(crate::acquisition::Manager::register(
        db.clone(),
        crate::indexers::Settings::default(),
        &metrics,
        &mut scheduler,
        None,
        Some(client),
    )
    .await?)
}

#[tokio::test]
async fn pack_cleanup_rechecks_protection_history_playback_and_confirmation() -> anyhow::Result<()>
{
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("db");
    let db = Arc::new(Database::open(&path).await?);
    db.initialize_retention(Retention::Balanced).await?;
    let state = Arc::new(AtomicUsize::new(0));
    let url = server(&db, state.clone()).await?;
    let ids = [episode(&db).await?, episode(&db).await?];
    let service = fixture(&db, dir.path(), &url, ids).await?;
    rusqlite::Connection::open(path)?.execute(
        "UPDATE retention_units SET completed_at=unixepoch('2024-01-01')",
        [],
    )?;
    // Simulate a missed playback event and a lost expiry task.
    rusqlite::Connection::open(dir.path().join("db"))?.execute_batch(
        "DELETE FROM scheduled_jobs WHERE kind='retention';
         UPDATE retention_units SET expires_at=NULL;",
    )?;
    service.repair_downloads().await?;
    assert!(
        db.upcoming_jobs(20)
            .await?
            .iter()
            .any(|job| job.kind == "retention" && job.scope == "abc")
    );
    assert!(
        db.retention_units("abc")
            .await?
            .iter()
            .all(|unit| unit.expires_at.is_some())
    );
    assert!(service.review_cleanup(false).await.is_err());
    assert!(service.cleanup("abc", None).await.is_err());
    state.store(1, Ordering::SeqCst);
    assert!(service.review_cleanup(false).await?.is_empty());
    state.store(2, Ordering::SeqCst);
    assert!(!service.cleanup("abc", None).await?);
    assert!(db.request_for(ids[0]).await?.is_some());

    state.store(3, Ordering::SeqCst);
    let choices = service.review_cleanup(false).await?;
    assert_eq!(choices.len(), 1);
    assert_eq!(choices[0].bytes, 10);
    assert!(!service.cleanup("abc", Some(&ids[..1])).await?);
    let key = ids[1].to_string();
    db.set_retention(&key, Some(Retention::KeepEverything))
        .await?;
    assert!(!service.cleanup("abc", Some(&ids)).await?);
    assert!(!service.cleanup("abc", None).await?);
    db.set_retention(&key, None).await?;
    assert!(service.cleanup("abc", None).await?);
    assert!(db.nzb_job("abc").await?.unwrap().removing);

    // A viewer starts playback after expiry but before the client retry.
    state.store(2, Ordering::SeqCst);
    assert!(!db.removal_safe("abc").await?);
    state.store(3, Ordering::SeqCst);
    assert!(db.removal_safe("abc").await?);
    for id in ids {
        assert!(db.request_for(id).await?.is_none());
    }
    Ok(())
}

#[tokio::test]
async fn requester_history_and_explicit_early_cleanup_before_pack_deadline() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("db");
    let db = Arc::new(Database::open(&path).await?);
    db.history
        .get_or_init(|| crate::configuration::History::Requester);
    db.initialize_retention(Retention::SaveSpace).await?;
    let url = server(&db, Arc::new(AtomicUsize::new(4))).await?;
    let ids = [episode(&db).await?, episode(&db).await?];
    let service = fixture(&db, dir.path(), &url, ids).await?;
    assert!(service.review_cleanup(false).await?.is_empty());
    rusqlite::Connection::open(path)?
        .execute("UPDATE acquisition_titles SET requested_by='requester'", [])?;
    assert!(!service.cleanup("abc", None).await?);
    assert_eq!(service.review_cleanup(false).await?.len(), 1);
    assert!(service.cleanup("abc", Some(&ids)).await?);
    Ok(())
}
