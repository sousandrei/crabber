use axum::{Extension, Router};
use connectrpc::{
    ErrorCode,
    client::{ClientConfig, ServiceTransport},
};

use super::*;
use crate::{
    media::{CollectionId, CollectionKind, Membership},
    rpc::{messages::crabber::v1 as api, services::crabber::v1::DiscoveryServiceClient},
};

fn client(discovery: Discovery) -> DiscoveryServiceClient<ServiceTransport<Router>> {
    let (_, shutdown) = tokio::sync::watch::channel(());
    let routes = crate::rpc::routes(shutdown).layer(Extension(discovery));
    let config = ClientConfig::new("http://localhost".parse().unwrap());
    DiscoveryServiceClient::new(ServiceTransport::new(routes), config)
}

#[tokio::test]
async fn search_exposes_partial_results_and_only_stable_links() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Arc::new(Database::open(&dir.path().join("db")).await?);
    let title = movie(&db).await?;
    let id = title.item.id().to_string();
    let (service, _) = setup(
        &db,
        Arc::new(move |request| {
            let title = title.clone();
            Box::pin(async move {
                match request.source {
                    Source::Radarr => Ok(vec![ProviderResult::Stored(title)]),
                    Source::AniList => Ok(vec![ProviderResult::Ambiguous(Box::new(title))]),
                    _ => Err(Error::Unavailable),
                }
            })
        }),
    );
    let api = client(service);
    let response = api
        .search(api::SearchRequest {
            query: "example".into(),
            ..Default::default()
        })
        .await?;
    let results = response.into_owned();
    assert_eq!(results.titles.len(), 2);
    assert_eq!(results.titles[0].id.as_deref(), Some(id.as_str()));
    assert_eq!(results.titles[1].id, None);
    assert_eq!(
        results.status.unavailable[0].as_known(),
        Some(api::DiscoverySource::Skyhook)
    );

    let trending = api
        .get_trending_movies(api::GetTrendingMoviesRequest::default())
        .await?
        .into_owned();
    assert_eq!(trending.titles[0].id.as_deref(), Some(id.as_str()));
    let detail = api
        .get_title(api::GetTitleRequest {
            id,
            ..Default::default()
        })
        .await?;
    assert_eq!(detail.view().title.display_title, "Example");
    db.close().await;
    Ok(())
}

#[tokio::test]
async fn navigates_specials_and_episodes_without_a_network_request() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Arc::new(Database::open(&dir.path().join("db")).await?);
    let (service, _) = setup(&db, Arc::new(|_| panic!("unexpected fetch")));
    let api = client(service);
    let series = Item::Collection(CollectionId::generate(), CollectionKind::Series);
    let specials = Item::Collection(CollectionId::generate(), CollectionKind::Specials);
    let special = Item::Media(MediaId::generate(), MediaKind::Special);

    for item in [series, specials, special] {
        let title = Title {
            item,
            audience: Audience::General,
            anime: false,
            metadata: Metadata {
                title: "Fallback".into(),
                original_title: Some("Original".into()),
                ..Metadata::default()
            },
            external_ids: std::collections::BTreeSet::new(),
        };
        db.resolve_or_insert(&title).await?;
    }
    db.set_membership(Membership::new(series, specials, Some(0))?)
        .await?;
    db.set_membership(Membership::new(specials, special, Some(7))?)
        .await?;

    let groups = api
        .list_seasons(api::ListSeasonsRequest {
            series_id: series.id().to_string(),
            ..Default::default()
        })
        .await?
        .into_owned();
    assert_eq!(groups.seasons[0].position, Some(0));
    let parent_id = groups.seasons[0].title.id.clone().unwrap();
    let items = api
        .list_episodes(api::ListEpisodesRequest {
            parent_id,
            ..Default::default()
        })
        .await?
        .into_owned();
    assert_eq!(items.episodes[0].position, Some(7));
    assert_eq!(items.episodes[0].title.display_title, "Original");
    assert_eq!(
        items.episodes[0].title.kind.as_known(),
        Some(api::TitleKind::Special)
    );

    let id = special.id().to_string();
    let missing = api
        .get_artwork(api::GetArtworkRequest {
            id: id.clone(),
            kind: api::ArtworkKind::Poster.into(),
            ..Default::default()
        })
        .await;
    assert_eq!(missing.err().unwrap().code, ErrorCode::NotFound);
    let invalid = api
        .list_seasons(api::ListSeasonsRequest {
            series_id: id,
            ..Default::default()
        })
        .await;
    assert_eq!(invalid.err().unwrap().code, ErrorCode::InvalidArgument);
    db.close().await;
    Ok(())
}

#[tokio::test]
async fn rejects_invalid_and_disabled_requests_before_fetch() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Arc::new(Database::open(&dir.path().join("db")).await?);
    let (service, _) = setup(&db, Arc::new(|_| panic!("unexpected fetch")));
    let api = client(service);

    let invalid = api
        .get_title(api::GetTitleRequest {
            id: "42".into(),
            ..Default::default()
        })
        .await;
    assert_eq!(invalid.err().unwrap().code, ErrorCode::InvalidArgument);
    let kind = api.get_artwork(api::GetArtworkRequest::default()).await;
    assert_eq!(kind.err().unwrap().code, ErrorCode::InvalidArgument);
    let adult = api
        .search(api::SearchRequest {
            adult: true,
            query: "test".into(),
            ..Default::default()
        })
        .await;
    assert_eq!(adult.err().unwrap().code, ErrorCode::PermissionDenied);
    db.close().await;
    Ok(())
}

#[tokio::test]
async fn homepage_uses_only_configured_feeds_and_caches_each_row() -> anyhow::Result<()> {
    use api::HomepageFeed;
    let dir = tempfile::tempdir()?;
    let db = Arc::new(Database::open(&dir.path().join("db")).await?);
    let calls = Arc::new(AtomicUsize::default());
    let counted = calls.clone();
    let (mut service, _) = setup(
        &db,
        Arc::new(move |req| {
            counted.fetch_add(1, Ordering::Relaxed);
            Box::pin(async move {
                if req.mode == Mode::Adult {
                    assert!(matches!(
                        (req.source, req.action),
                        (Source::AniList, Action::AnimeFeed { .. })
                    ));
                    return Ok(vec![]);
                }
                assert_eq!(req.mode, Mode::General);
                match (req.source, req.action) {
                    (Source::Radarr, Action::Trending) | (Source::Tmdb, Action::Homepage(_)) => {
                        Ok(vec![])
                    }
                    _ => panic!("unexpected homepage request"),
                }
            })
        }),
    );
    let basic = client(service.clone());
    let page = basic
        .get_homepage(api::GetHomepageRequest::default())
        .await?
        .into_owned();
    assert_eq!(page.rows.len(), 1);
    assert_eq!(
        page.rows[0].feed.as_known(),
        Some(api::HomepageFeed::TrendingMovies)
    );

    service.tmdb_enabled = true;
    let full = client(service.clone());
    for _ in 0..2 {
        let response = full
            .get_homepage(api::GetHomepageRequest::default())
            .await?
            .into_owned();
        let feeds: Vec<_> = response
            .rows
            .iter()
            .map(|row| row.feed.as_known().unwrap())
            .collect();

        assert_eq!(
            feeds,
            [
                HomepageFeed::TrendingMovies,
                HomepageFeed::TrendingSeries,
                HomepageFeed::UpcomingMovies,
                HomepageFeed::UpcomingSeries
            ]
        );
    }

    service.set_adult_enabled(true);
    let adult = full
        .get_homepage(api::GetHomepageRequest {
            adult: true,
            ..Default::default()
        })
        .await?
        .into_owned();
    assert_eq!(
        adult
            .rows
            .iter()
            .map(|row| row.feed.as_known())
            .collect::<Vec<_>>(),
        [
            Some(HomepageFeed::TrendingAnime),
            Some(HomepageFeed::UpcomingAnime)
        ]
    );
    assert_eq!(calls.load(Ordering::Relaxed), 7);
    db.close().await;
    Ok(())
}
