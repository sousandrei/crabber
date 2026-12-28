mod library;
pub(crate) mod rpc;
use super::*;
use axum::{Router, http::Uri, routing::get};
use std::sync::atomic::{AtomicUsize, Ordering};

pub(crate) async fn source(
    kind: &str,
    payload: Vec<u8>,
    title: &str,
) -> anyhow::Result<(indexers::Settings, Arc<AtomicUsize>)> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let endpoint = format!("http://{}/api", listener.local_addr()?);
    let count = Arc::new(AtomicUsize::new(0));
    let calls = count.clone();
    let xml = format!(
        r#"<rss xmlns:newznab="urn:test"><channel>
    <item><title>Fixture.S01.1080p.HDCAM</title><enclosure url="/ignored" length="12"/></item>
    <item><title>{title}</title><enclosure url="/payload" length="49152"/></item></channel></rss>"#
    );
    let caps = r#"<caps><searching><tv-search available="yes" supportedParams="q,season,ep"/></searching></caps>"#;
    let api = move |uri: Uri| {
        let params: BTreeMap<_, _> = url::form_urlencoded::parse(uri.query().unwrap().as_bytes())
            .into_owned()
            .collect();
        let xml = xml.clone();
        let calls = calls.clone();

        async move {
            assert_eq!(params["apikey"], "fixture");
            match params["t"].as_str() {
                "caps" => caps.to_string(),
                "tvsearch" => {
                    calls.fetch_add(1, Ordering::SeqCst);
                    assert_eq!(params["season"], "1");
                    xml
                }
                _ => panic!("unexpected query"),
            }
        }
    };
    let routes = Router::new()
        .route("/api", get(api))
        .route("/payload", get(move || async move { payload }));
    tokio::spawn(axum::serve(listener, routes).into_future());
    let config = serde_json::from_value(
        serde_json::json!({"sources":{"fixture":{"kind":kind,"key":"fixture","url":endpoint}}}),
    )?;
    Ok((config, count))
}

pub(crate) fn request(ids: &[MediaId]) -> Request {
    Request {
        query: Query {
            title: "Fixture".into(),
            season: Some(1),
            episode: (ids.len() == 1).then_some(1),
            category: 5000,
            ..Query::default()
        },
        titles: ids
            .iter()
            .enumerate()
            .map(|(i, id)| (*id, Some(u32::try_from(i + 1).unwrap())))
            .collect(),
        quality: Quality::FullHd,
        preferred: None,
        allow_pack: false,
        availability: Availability::AcceptLower,
        language: None,
    }
}

#[tokio::test]
async fn viewers_share_one_normalized_search_and_credentials_survive_restart() -> anyhow::Result<()>
{
    let dir = tempfile::tempdir()?;
    let db = Arc::new(Database::open(&dir.path().join("db")).await?);
    let mut registry = crate::metrics::registry();
    let mut scheduler = Scheduler::new(
        db.clone(),
        crate::scheduler::SchedulerMetrics::register(&mut registry),
    );
    let metrics = crabber_http::Metrics::register(&mut registry);
    let (mut config, calls) = source("nzbgeek", vec![], "Fixture.S01E01.1080p.WEB-DL").await?;
    let source = config.sources.remove("fixture").unwrap();
    let indexers = Indexers::register(db.clone(), config, &metrics, &mut scheduler).await?;
    indexers.save("fixture", source).await?;
    let req = request(&[MediaId::generate()]);
    let mut query = req.query.clone();
    query.title = "  FIXTURE ".into();
    let (a, b) = tokio::join!(
        indexers.search(req.query.clone(), &[Protocol::Usenet]),
        indexers.search(query, &[Protocol::Usenet])
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(a.releases.len(), b.releases.len());
    assert_eq!(rank::rank(&req, a.releases, &[], &[]).len(), 1);

    let mut season = req.query.clone();
    season.episode = None;
    indexers.search(season.clone(), &[Protocol::Usenet]).await;
    indexers.refresh_query(req.query.clone()).await;
    indexers
        .search(req.query.clone(), &[Protocol::Usenet])
        .await;
    indexers.search(season, &[Protocol::Usenet]).await;
    assert_eq!(calls.load(Ordering::SeqCst), 4);

    let mut scheduler = Scheduler::new(
        db.clone(),
        crate::scheduler::SchedulerMetrics::register(&mut crate::metrics::registry()),
    );
    let restored = Indexers::register(
        db.clone(),
        indexers::Settings::default(),
        &metrics,
        &mut scheduler,
    )
    .await?;
    assert_eq!(
        restored
            .search(req.query.clone(), &[Protocol::Usenet])
            .await
            .releases
            .len(),
        2
    );
    assert_eq!(calls.load(Ordering::SeqCst), 5);
    db.close().await;
    Ok(())
}

#[test]
fn rejects_partial_episode_coverage() {
    let request = Request {
        query: Query {
            title: "Fixture".into(),
            season: Some(1),
            episode: Some(3),
            ..Query::default()
        },
        titles: vec![(MediaId::generate(), Some(4))],
        quality: Quality::FullHd,
        preferred: None,
        allow_pack: false,
        availability: Availability::Upgrade,
        language: None,
    };
    assert!(!request.valid());
}

pub(crate) async fn acquire(
    db: &Arc<Database>,
    scheduler: &mut Scheduler,
    settings: indexers::Settings,
    ids: &[MediaId],
    torrent: Option<torrents::Manager>,
    nzb: Option<usenet::Manager>,
) -> anyhow::Result<(String, rpc::Client)> {
    let metrics = crabber_http::Metrics::register(&mut crate::metrics::registry());
    let manager =
        Manager::register(db.clone(), settings, &metrics, scheduler, torrent, nzb).await?;
    let request = request(ids);
    let (id, client) = rpc::download(&manager, scheduler, &metrics, ids).await?;
    manager.reconcile(&id).await?;
    assert_eq!(
        manager.status(&id).await?.unwrap().quality,
        Some(Quality::FullHd)
    );
    assert!(matches!(
        manager.request(&request).await,
        Err(Error::Invalid)
    ));
    Ok((db.current_transfer(&id).await?.unwrap().id, client))
}

#[tokio::test]
async fn library_and_activity_isolate_catalogs_without_hiding_internal_jobs() -> anyhow::Result<()>
{
    use crate::media::{Audience, Item, MediaKind, Title};
    let temp = tempfile::tempdir()?;
    let db = Database::open(&temp.path().join("db")).await?;
    let scene = MediaId::generate();
    let movie = MediaId::generate();
    for (id, kind, audience, key) in [
        (scene, MediaKind::Scene, Audience::Adult, "scene"),
        (movie, MediaKind::Movie, Audience::General, "movie"),
    ] {
        db.resolve_or_insert(&Title {
            item: Item::Media(id, kind),
            audience,
            anime: false,
            metadata: crate::media::Metadata {
                title: "Fixture".into(),
                ..Default::default()
            },
            external_ids: std::collections::BTreeSet::new(),
        })
        .await?;
        assert!(db.request_media(key, "{}", &[id]).await?);
    }

    for (audience, id) in [("general", movie), ("adult", scene)] {
        let library = db.library_page("", "", audience).await?;
        let activity = db.activity(audience).await?;
        assert_eq!((library.len(), activity.len()), (1, 1));
        assert_eq!(library[0].id, id.to_string());
        assert_eq!(activity[0].media_id, id.to_string());
    }
    assert!(db.library_page("", "scene", "general").await?.is_empty());
    assert_eq!(
        db.activity_for(Some(&scene.to_string()), None).await?[0].kind,
        "scene"
    );
    db.close().await;
    Ok(())
}

#[tokio::test]
async fn simultaneous_reservations_cannot_overcommit_and_removal_releases_space()
-> anyhow::Result<()> {
    use crate::media::{Audience, Item, MediaKind, Title};
    let temp = tempfile::tempdir()?;
    let db = Database::open(&temp.path().join("db")).await?;
    for key in ["a", "b"] {
        let id = MediaId::generate();
        db.resolve_or_insert(&Title {
            item: Item::Media(id, MediaKind::Movie),
            audience: Audience::General,
            anime: false,
            metadata: crate::media::Metadata {
                title: key.into(),
                ..Default::default()
            },
            external_ids: std::collections::BTreeSet::new(),
        })
        .await?;
        assert!(db.request_media(key, "{}", &[id]).await?);
    }
    let (a, b) = tokio::try_join!(
        db.reserve_space("a", 80, 100, "{}", None),
        db.reserve_space("b", 80, 100, "{}", None)
    )?;
    assert!(matches!((a, b), (100, 20) | (20, 100)));
    assert_eq!(db.reserved_bytes().await?, 80);
    let (winner, other) = if a == 100 { ("a", "b") } else { ("b", "a") };
    // Crash between reserving space and recording client ownership.
    db.repair_reservations().await?;
    assert_eq!(db.reserve_space(other, 80, 100, "{}", None).await?, 100);
    assert_eq!(db.reserve_space(winner, 80, 100, "{}", None).await?, 20);
    db.release_space(other).await?;
    assert_eq!(db.reserve_space(winner, 80, 100, "{}", None).await?, 100);

    assert!(db.cancel_request(winner).await?);
    assert_eq!(db.reserved_bytes().await?, 0);
    assert_eq!(db.reserve_space(other, 80, 100, "{}", None).await?, 100);
    assert!(db.reserve_space(winner, 1, 100, "{}", None).await.is_err());
    db.close().await;
    Ok(())
}

/// Read-only provider check. Only the preset endpoint receives the configured key.
#[tokio::test]
#[ignore = "requires NZBGeek credentials and consumes live API searches"]
async fn nzbgeek_live_search() -> anyhow::Result<()> {
    let mut settings = crate::configuration::Deployment::load(None)
        .and_then(|deployment| deployment.resolve(Vec::new()))
        .map_err(|_| anyhow::anyhow!("invalid deployment settings"))?;
    let source = settings
        .indexers
        .sources
        .remove("nzbgeek")
        .ok_or_else(|| anyhow::anyhow!("missing NZBGeek preset"))?;
    anyhow::ensure!(
        source.kind == indexers::Kind::Nzbgeek && source.url.is_none(),
        "expected default NZBGeek endpoint"
    );

    let dir = tempfile::tempdir()?;
    let db = Arc::new(Database::open(&dir.path().join("test.db")).await?);
    let mut registry = crate::metrics::registry();
    let mut scheduler = Scheduler::new(
        db.clone(),
        crate::scheduler::SchedulerMetrics::register(&mut registry),
    );
    let metrics = crabber_http::Metrics::register(&mut registry);
    let indexers = Indexers::register(
        db.clone(),
        indexers::Settings::default(),
        &metrics,
        &mut scheduler,
    )
    .await?;
    let categories = indexers.save("nzbgeek", source).await?;
    eprintln!("NZBGeek reported {} categories", categories.len());

    let mut movie = request(&[MediaId::generate()]);
    movie.query = Query {
        title: "Night of the Living Dead".into(),
        year: Some(1968),
        category: 2000,
        ..Query::default()
    };
    movie.titles[0].1 = None;
    let mut episode = request(&[MediaId::generate()]);
    episode.query.title = "Star Trek".into();

    for (scope, selection) in [("movie", movie), ("episode", episode)] {
        let result = indexers
            .search(selection.query.clone(), &[Protocol::Usenet])
            .await;
        anyhow::ensure!(!result.timed_out, "{scope} selection deadline exceeded");
        if let Some(error) = result.errors.get("nzbgeek") {
            anyhow::bail!("{scope} search failed: {error}");
        }
        let count = result.releases.len();
        let eligible = rank::rank(&selection, result.releases, &[], &[]).len();
        eprintln!("{scope}: {count} parsed, {eligible} eligible");
    }
    db.close().await;
    Ok(())
}
