use super::*;
use crate::{
    database::nzb,
    media::{Audience, Item, MediaKind, Metadata, Title},
    scheduler::SchedulerMetrics,
};

#[tokio::test]
async fn indexing_survives_restart_and_a_stale_check_cannot_replace_a_retry() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("db");
    let db = Database::open(&path).await?;
    let key = MediaId::generate().to_string();
    db.start_library_check(&key).await?;
    let initial = db.upcoming_jobs(1).await?.remove(0);
    db.advance_library_check(initial.revision, 30).await?;
    db.finish_job(initial.revision, None).await?;
    db.close().await;

    let db = Database::open(&path).await?;
    let next = db.upcoming_jobs(1).await?.remove(0);
    assert_eq!(next.next_run, initial.scheduled_at + 30);
    db.start_library_check(&key).await?;
    db.advance_library_check(next.revision, 60).await?;
    let retry = db.upcoming_jobs(1).await?.remove(0);
    assert_eq!(retry.next_run, retry.scheduled_at + 10);
    Ok(())
}

#[tokio::test]
async fn verified_changes_survive_cleanup_and_preserve_the_jellyfin_path() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("db");
    let db = Arc::new(Database::open(&path).await?);
    let mut registry = crate::metrics::registry();
    let mut scheduler = Scheduler::new(db.clone(), SchedulerMetrics::register(&mut registry));
    let metrics = crabber_http::Metrics::register(&mut registry);

    let settings = serde_json::from_value(serde_json::json!({
        "url":"http://127.0.0.1:1",
        "paths":{"local":dir.path(),"remote":"/mnt/library"}
    }))?;
    Library::register(
        &db,
        Some(settings),
        Some(dir.path().join("movies")),
        &metrics,
        &mut scheduler,
    )
    .await?;
    let id = MediaId::generate();
    db.resolve_or_insert(&Title {
        item: Item::Media(id, MediaKind::Movie),
        audience: Audience::General,
        anime: false,
        metadata: Metadata {
            title: "Local".into(),
            ..Metadata::default()
        },
        external_ids: std::collections::BTreeSet::new(),
    })
    .await?;

    let mut file = nzb::Title {
        id,
        season: None,
        episode: None,
        output: None,
        stamp: None,
    };
    assert!(db.reserve_nzb("one", std::slice::from_ref(&file)).await?);
    assert!(db.upcoming_jobs(10).await?.is_empty());
    file.output = Some("crabber-one/local.mkv".into());
    file.stamp = Some("verified".into());
    db.update_nzb("one", "remote", "Completed", &[file]).await?;
    db.finish_nzb("one").await?;
    db.close().await;

    let reopened = Database::open(&path).await?;
    let changes = reopened.upcoming_jobs(10).await?;
    assert_eq!(changes.len(), 2);
    for (job, expected) in changes.iter().zip(["Created", "Deleted"]) {
        assert_eq!(job.kind, "jellyfin");
        let (stored, mapped, action): (MediaId, String, String) = serde_json::from_str(&job.scope)?;
        assert_eq!(stored, id);
        assert_eq!(mapped, "/mnt/library/movies/crabber-one/local.mkv");
        assert_eq!(action, expected);
    }
    assert!(reopened.nzb_job("one").await?.is_none());
    Ok(())
}

use axum::{
    Router,
    routing::{get, post},
};
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};

pub(crate) async fn account_fixture(db: &Database, logins: Arc<AtomicUsize>) -> Result<Router> {
    let id = "d91ea3078164489f9ee88c8df74ca004";
    let account = super::account::Account {
        administrator: true,
        id: id.into(),
        name: "crabber-fixture".into(),
        password: "fixture-secret".into(),
    };
    let encrypted = crate::secret::seal(&db.credential_file(), "jellyfin-account:test", &account)?;
    db.pin_jellyfin("test", &encrypted, None).await?;

    let user = json!({"Id":id,"Policy":{"IsAdministrator":true,"IsHidden":true,"IsDisabled":false,"EnableAllFolders":false,"EnabledFolders":["movies"],"EnableContentDeletion":false}});
    let info = user.to_string();
    Ok(Router::new()
        .route(
            "/jf/System/Info/Public",
            get(|| async { r#"{"Id":"test"}"# }),
        )
        .route("/jf/Users/Me", get(move || async move { info }))
        .route(
            "/jf/Users/AuthenticateByName",
            post(move |body: String| {
                let login = logins.fetch_add(1, Ordering::SeqCst);
                let user = user.clone();
                async move {
                    let body: serde_json::Value = serde_json::from_str(&body).unwrap();
                    assert_eq!(body["Username"], "crabber-fixture");
                    assert_eq!(body["Pw"], "fixture-secret");
                    json!({"ServerId":"test","User":user,"AccessToken":format!("token-{login}")})
                        .to_string()
                }
            }),
        ))
}

#[tokio::test]
async fn simultaneous_expired_requests_share_one_service_login_after_restart() -> Result<()> {
    use axum::http::{HeaderMap, StatusCode};
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("db");
    let original = Database::open(&path).await?;
    let logins = Arc::new(AtomicUsize::new(0));
    let routes = account_fixture(&original, logins.clone()).await?.route(
        "/jf/Items",
        get(|headers: HeaderMap| async move {
            if headers["authorization"]
                .to_str()
                .unwrap()
                .contains("token-0")
            {
                (StatusCode::UNAUTHORIZED, "")
            } else {
                (StatusCode::OK, r#"{"Items":[],"TotalRecordCount":0}"#)
            }
        }),
    );
    original.close().await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("http://{}/jf", listener.local_addr()?);
    tokio::spawn(axum::serve(listener, routes).into_future());

    let db = Arc::new(Database::open(&path).await?);
    let mut registry = crate::metrics::registry();
    let mut scheduler = Scheduler::new(db.clone(), SchedulerMetrics::register(&mut registry));
    let metrics = crabber_http::Metrics::register(&mut registry);
    let settings = serde_json::from_value(json!({"url":url}))?;
    Library::register(&db, Some(settings), None, &metrics, &mut scheduler).await?;
    let library = db.library.get().unwrap();
    let query = || {
        library.request(&db, |client| async move {
            client.candidates("Movie", "Test").await
        })
    };
    let (a, b) = tokio::try_join!(query(), query())?;
    assert!(a.is_empty() && b.is_empty());
    assert_eq!(logins.load(Ordering::SeqCst), 2);
    Ok(())
}

#[tokio::test]
async fn missing_socket_rechecks_only_tracked_items_without_a_viewer() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Arc::new(Database::open(&dir.path().join("db")).await?);
    let id = MediaId::generate();
    let item = "213b69d361905f9faed1c7eb7dbbfe3b";
    db.resolve_or_insert(&Title {
        item: Item::Media(id, MediaKind::Movie),
        audience: Audience::General,
        anime: false,
        metadata: Metadata {
            title: "Local".into(),
            ..Metadata::default()
        },
        external_ids: std::collections::BTreeSet::new(),
    })
    .await?;
    db.match_jellyfin(TitleId::Media(id), item).await?;
    assert!(db.request_media("watch", "{}", &[id]).await?);

    // /socket returns 404 while the authenticated HTTP API is available.
    let routes = account_fixture(&db, Arc::default()).await?.route(
        "/jf/Items",
        get(move |uri: axum::http::Uri| async move {
            assert!(uri.query().unwrap().contains(&format!("ids={item}")));
            r#"{"Items":[],"TotalRecordCount":0}"#
        }),
    );
    let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("http://{}/jf", socket.local_addr()?);
    tokio::spawn(axum::serve(socket, routes).into_future());

    let mut registry = crate::metrics::registry();
    let mut scheduler = Scheduler::new(db.clone(), SchedulerMetrics::register(&mut registry));
    let metrics = crabber_http::Metrics::register(&mut registry);
    let settings = serde_json::from_value(json!({"url":url}))?;
    Library::register(&db, Some(settings), None, &metrics, &mut scheduler).await?;
    let listener = tokio::spawn({
        let db = db.clone();
        async move { listen(&db).await }
    });
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while db.jellyfin_item(TitleId::Media(id)).await?.is_some() {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        Ok::<(), sqlx::Error>(())
    })
    .await??;
    listener.abort();
    assert!(
        db.upcoming_jobs(10)
            .await?
            .iter()
            .any(|j| j.kind == "acquisition" && j.scope == "watch")
    );
    Ok(())
}

mod upgrade;

#[tokio::test]
async fn empty_seasons_do_not_keep_a_series_watchable() -> Result<()> {
    use crate::media::{CollectionId, CollectionKind, ExternalId};

    let dir = tempfile::tempdir()?;
    let db = Arc::new(Database::open(&dir.path().join("db")).await?);
    let series = Item::Collection(CollectionId::generate(), CollectionKind::Series);
    db.resolve_or_insert(&Title {
        item: series,
        audience: Audience::General,
        anime: false,
        metadata: Metadata {
            title: "Example".into(),
            ..Metadata::default()
        },
        external_ids: [ExternalId::new("tvdb", "42")?].into(),
    })
    .await?;

    let item = "213b69d361905f9faed1c7eb7dbbfe3b";
    let episodes = Arc::new(AtomicUsize::new(1));
    let count = episodes.clone();
    let routes = account_fixture(&db, Arc::default()).await?.route(
        "/jf/Items",
        get(move |uri: axum::http::Uri| {
            let present = count.load(Ordering::SeqCst) > 0;
            async move {
                let query = uri.query().unwrap();
                if query.contains("parentId=") {
                    assert!(query.contains(item) && query.contains("includeItemTypes=Episode"));
                    if !present {
                        return json!({"Items":[],"TotalRecordCount":0}).to_string();
                    }
                    return json!({"Items":[{"Id":"episode","Type":"Episode","Path":"/show/episode.mkv"}],"TotalRecordCount":1}).to_string();
                }
                json!({"Items":[{"Id":item,"Type":"Series","ChildCount":2,"ProviderIds":{"Tvdb":"42"}}],"TotalRecordCount":1}).to_string()
            }
        }),
    );
    let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("http://{}/jf", socket.local_addr()?);
    tokio::spawn(axum::serve(socket, routes).into_future());

    let mut registry = crate::metrics::registry();
    let mut scheduler = Scheduler::new(db.clone(), SchedulerMetrics::register(&mut registry));
    let metrics = crabber_http::Metrics::register(&mut registry);
    let settings = serde_json::from_value(json!({"url":url}))?;
    Library::register(&db, Some(settings), None, &metrics, &mut scheduler).await?;
    let library = db.library.get().unwrap();
    assert!(library.lookup(&db, series.id(), None).await?.is_some());

    episodes.store(0, Ordering::SeqCst);
    assert!(library.lookup(&db, series.id(), None).await?.is_none());
    assert!(db.jellyfin_item(series.id()).await?.is_none());
    Ok(())
}
