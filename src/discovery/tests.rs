mod ongoing;
mod rpc;

use std::{sync::atomic::AtomicUsize, time::Duration};

use time::OffsetDateTime;
use tokio::{
    sync::{Barrier, oneshot},
    time::timeout,
};

use super::*;
use crate::{
    media::{Audience, ExternalId, Item, MediaId, MediaKind, Metadata, Title},
    providers::ProviderResult,
    scheduler::SchedulerMetrics,
};

fn setup(db: &Arc<Database>, fetch: Arc<Fetch>) -> (Discovery, Scheduler) {
    let mut runner = Scheduler::new(
        db.clone(),
        SchedulerMetrics::register(&mut crate::metrics::registry()),
    );
    let metrics = crabber_http::Metrics::register(&mut crate::metrics::registry());
    let service = Discovery::with_fetch(
        db.clone(),
        &mut runner,
        fetch,
        Arc::default(),
        &metrics,
        false,
    )
    .unwrap();
    (service, runner)
}

async fn movie(db: &Database) -> anyhow::Result<Title> {
    let title = Title {
        item: Item::Media(MediaId::generate(), MediaKind::Movie),
        audience: Audience::General,
        anime: false,
        metadata: Metadata {
            title: "Example".into(),
            ..Metadata::default()
        },
        external_ids: [ExternalId::new("tmdb", "42")?].into(),
    };
    db.resolve_or_insert(&title).await?;
    Ok(title)
}

#[tokio::test]
async fn simultaneous_searches_share_work_and_ordered_ids_survive_restart() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("db");
    let db = Arc::new(Database::open(&path).await?);
    let mut title = movie(&db).await?;
    let barrier = Arc::new(Barrier::new(3));
    let calls = Arc::new(AtomicUsize::default());
    let counted = calls.clone();
    let fixture = title.clone();
    let (service, _) = setup(
        &db,
        Arc::new(move |req| {
            counted.fetch_add(1, Ordering::Relaxed);
            let gate = barrier.clone();
            let entry = fixture.clone();
            Box::pin(async move {
                gate.wait().await;
                let mut rows = vec![ProviderResult::Stored(entry.clone())];
                if req.source == Source::Skyhook {
                    rows.push(ProviderResult::Ambiguous(Box::new(entry)));
                }
                Ok(rows)
            })
        }),
    );

    let (a, b) = timeout(Duration::from_secs(5), async {
        tokio::try_join!(
            service.search(" example ", Mode::General),
            service.search("example", Mode::General)
        )
    })
    .await??;
    assert_eq!(calls.load(Ordering::Relaxed), 3);
    for page in [a, b] {
        assert!(matches!(
            &page.items[..],
            [ProviderResult::Stored(_), ProviderResult::Ambiguous(_)]
        ));
    }

    title.metadata.title = "Updated".into();
    db.update_metadata(title.item.id(), &title.metadata).await?;
    db.close().await;
    let db = Arc::new(Database::open(&path).await?);
    let (service, _) = setup(&db, Arc::new(|_| panic!("fresh cache hit")));
    let page = service.search("example", Mode::General).await?;
    assert!(
        matches!(&page.items[..],[ProviderResult::Stored(t),ProviderResult::Ambiguous(_)] if t == &title)
    );
    db.close().await;
    Ok(())
}

#[tokio::test]
async fn stale_views_share_a_job_and_failure_preserves_previous_data() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Arc::new(Database::open(&dir.path().join("db")).await?);
    let title = movie(&db).await?;
    let req = Request {
        mode: Mode::General,
        source: Source::Radarr,
        action: Action::Trending,
    };
    let scope = serde_json::to_string(&req)?;
    let previous = serde_json::to_string(&vec![cache::Hit::Stored(title.item.id())])?;
    db.save_discovery(&scope, 0, &previous).await?;
    let (service, runner) = setup(
        &db,
        Arc::new(|_| Box::pin(async { Err(Error::Provider("offline".into())) })),
    );

    for _ in 0..2 {
        let page = service.trending_movies(Mode::General).await?;
        assert_eq!(page.refreshing, [Source::Radarr]);
        assert_eq!(page.items.len(), 1);
    }
    assert_eq!(db.upcoming_jobs(2).await?.len(), 1);

    let (stop, stopping) = oneshot::channel();
    let task = tokio::spawn(runner.run(stopping));
    timeout(Duration::from_secs(5), async {
        while db.upcoming_jobs(1).await.unwrap()[0].failures == 0 {
            tokio::task::yield_now().await;
        }
    })
    .await?;
    stop.send(()).unwrap();
    task.await?;
    assert_eq!(db.discovery_cache(&scope).await?, Some((0, previous)));
    db.close().await;
    Ok(())
}

#[tokio::test]
async fn modes_partial_results_and_empty_pages_are_distinct() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Arc::new(Database::open(&dir.path().join("db")).await?);
    let calls = Arc::new(AtomicUsize::default());
    let counted = calls.clone();
    let (service, _) = setup(
        &db,
        Arc::new(move |req| {
            counted.fetch_add(1, Ordering::Relaxed);
            Box::pin(async move {
                if req.source == Source::Skyhook {
                    return Err(Error::Unavailable);
                }
                Ok(vec![])
            })
        }),
    );

    assert!(matches!(
        service.search("same", Mode::Adult).await,
        Err(Error::AdultDisabled)
    ));
    let general = service.search("same", Mode::General).await?;
    assert_eq!(general.unavailable, [Source::Skyhook]);
    service.set_adult_enabled(true);
    for _ in 0..2 {
        let page = service.search("same", Mode::Adult).await?;
        assert_eq!(page.unavailable, []);
        assert!(page.items.is_empty());
    }
    assert_eq!(calls.load(Ordering::Relaxed), 6);
    service.set_adult_enabled(false);
    assert!(matches!(
        service.search("same", Mode::Adult).await,
        Err(Error::AdultDisabled)
    ));
    db.close().await;
    Ok(())
}

#[test]
fn freshness_boundaries() {
    let now = OffsetDateTime::now_utc().unix_timestamp();
    let id = crate::media::TitleId::Media(MediaId::generate());
    for (action, ttl) in [
        (Action::Search("a".into()), 1800),
        (Action::Trending, 21600),
        (Action::Details(id, "42".into()), 86400),
    ] {
        let req = Request {
            mode: Mode::General,
            source: Source::Radarr,
            action,
        };
        assert!(req.fresh(now - ttl + 1, now));
        assert!(!req.fresh(now - ttl, now));
    }
}

#[tokio::test]
async fn catalog_navigation_filters_each_member_and_keeps_episode_numbers() -> anyhow::Result<()> {
    use crate::media::{CollectionId, CollectionKind, Membership};
    let dir = tempfile::tempdir()?;
    let db = Arc::new(Database::open(&dir.path().join("db")).await?);
    let (service, _) = setup(&db, Arc::new(|_| panic!("local navigation must not fetch")));
    let parent = CollectionId::generate();
    let mut group = movie(&db).await?;
    group.external_ids.clear();
    group.item = Item::Collection(parent, CollectionKind::Season);
    db.resolve_or_insert(&group).await?;

    for (number, audience) in [
        (3, Audience::General),
        (2, Audience::Adult),
        (1, Audience::General),
    ] {
        let mut entry = group.clone();
        entry.item = Item::Media(MediaId::generate(), MediaKind::Episode);
        entry.audience = audience;
        db.resolve_or_insert(&entry).await?;
        db.set_membership(Membership::new(group.item, entry.item, Some(number))?)
            .await?;
    }

    let id = parent.to_string();
    assert_eq!(service.lookup(&id, Mode::General).await?, group.item);
    let members = service.members(parent, Mode::General).await?;
    assert_eq!(
        members.iter().map(|m| m.position).collect::<Vec<_>>(),
        [Some(1), Some(3)]
    );
    let page = service
        .details(members[0].title.item.id(), Mode::General)
        .await?;
    assert_eq!(page.items.len(), 1);

    service.set_adult_enabled(true);
    assert!(matches!(
        service.lookup(&id, Mode::Adult).await,
        Err(Error::Unavailable)
    ));
    assert!(matches!(
        service.members(parent, Mode::Adult).await,
        Err(Error::Unavailable)
    ));
    db.close().await;
    Ok(())
}

#[tokio::test]
async fn homepage_falls_back_to_radarr_without_losing_other_rows() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Arc::new(Database::open(&dir.path().join("db")).await?);
    let title = movie(&db).await?;
    let (mut service, _) = setup(
        &db,
        Arc::new(move |req| {
            let title = title.clone();
            Box::pin(async move {
                match req.action {
                    Action::Trending => Ok(vec![ProviderResult::Stored(title)]),
                    Action::Homepage(tmdb::Feed::TrendingMovies | tmdb::Feed::TrendingSeries) => {
                        Err(Error::Unavailable)
                    }
                    Action::Homepage(_) => Ok(vec![]),
                    _ => panic!("unexpected request"),
                }
            })
        }),
    );
    service.tmdb_enabled = true;
    let rows = service.homepage(Mode::General).await?;
    assert_eq!(rows[0].1.items.len(), 1);
    assert_eq!(rows[0].1.unavailable, [Source::Tmdb]);
    assert_eq!(rows[1].1.unavailable, [Source::Tmdb]);
    assert_eq!(rows[2].1.unavailable, Vec::<Source>::new());
    assert_eq!(rows[3].1.unavailable, Vec::<Source>::new());
    db.close().await;
    Ok(())
}
