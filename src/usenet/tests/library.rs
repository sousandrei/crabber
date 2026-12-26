use super::*;
use axum::routing::{get, post};
use serde_json::{Value, json};
use tokio::time::{Duration, sleep, timeout};

pub(super) async fn register(manager: &Manager, scheduler: &mut Scheduler) -> anyhow::Result<()> {
    let db = &manager.db;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let settings = serde_json::from_value(json!({
        "url":format!("http://{}/jf", listener.local_addr()?),
        "public_url":"https://player.test/base",
        "paths":{"local":manager.folder(),"remote":"/media"}
    }))?;

    // Only scan files after Crabber has explicitly notified Jellyfin.
    let items = Arc::new(tokio::sync::Mutex::new(BTreeMap::<String, Value>::new()));
    let changes = items.clone();
    let routes = crate::library::tests::account_fixture(db, Arc::default()).await?
        .route("/jf/Sessions", get(|| async { "[]" }))
        .route("/jf/Library/Media/Updated", post(move |body: String| async move {
            let body: Value = serde_json::from_str(&body).unwrap();
            let mut catalog = changes.lock().await;
            let update = &body["Updates"][0];
            let path = update["Path"].as_str().unwrap();
            assert!(path.starts_with("/media/crabber-"));
            if update["UpdateType"] == "Created" {
                let episode = if path.ends_with("E01.mkv") {1} else {2};
                catalog.insert(path.into(),json!({
                    "Type":"Episode","Id":format!("{episode:032}"),"Path":path
                }));
            } else {
                assert_eq!(update["UpdateType"],"Deleted");
                catalog.remove(path);
            }
            axum::http::StatusCode::NO_CONTENT
        }))
        .route("/jf/Items", get(move || async move {
            let catalog = items.lock().await;
            json!({"Items":catalog.values().collect::<Vec<_>>(),"TotalRecordCount":catalog.len()}).to_string()
        }));
    tokio::spawn(axum::serve(listener, routes).into_future());

    let metrics = crabber_http::Metrics::register(&mut crate::metrics::registry());
    crate::library::Library::register(
        db,
        Some(settings),
        Some(manager.folder().into()),
        &metrics,
        scheduler,
    )
    .await
}

pub(super) async fn verify(db: &Database, ids: &[MediaId], present: bool) -> anyhow::Result<()> {
    for (index, id) in ids.iter().enumerate() {
        let title = crate::media::TitleId::Media(*id);
        timeout(Duration::from_secs(10), async {
            while db.jellyfin_item(title).await?.is_some() != present {
                sleep(Duration::from_millis(50)).await;
            }
            Ok::<_, sqlx::Error>(())
        })
        .await??;

        let watch = db.library.get().unwrap().lookup(db, title, None).await?;
        let expected = present.then(|| {
            format!(
                "https://player.test/base/web/index.html#/details?id={:032}&serverId=test",
                index + 1
            )
        });
        assert_eq!(watch, expected);
    }
    Ok(())
}
