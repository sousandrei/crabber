use super::*;
use crate::{
    acquisition::{Availability, Manager, Preferences, Quality, Request as Download},
    indexers,
    media::{CollectionId, CollectionKind, Season, Series, TitleId},
    usenet,
};

fn title(item: Item, id: &str) -> Title {
    Title {
        item,
        audience: Audience::General,
        anime: false,
        metadata: Metadata {
            title: "Fixture".into(),
            ..Default::default()
        },
        external_ids: [ExternalId::new("tvdb", id).unwrap()].into(),
    }
}

fn show(count: u32) -> Series {
    let mut seasons = std::collections::BTreeMap::new();
    for number in 1..=count {
        let episodes = (1..=count)
            .map(|n| {
                let mut episode = title(
                    Item::Media(MediaId::generate(), MediaKind::Episode),
                    &format!("{number}0{n}"),
                );
                episode.metadata.releases.aired = OffsetDateTime::now_utc().date().next_day();
                (n, episode)
            })
            .collect();
        seasons.insert(
            number,
            Season {
                title: title(
                    Item::Collection(CollectionId::generate(), CollectionKind::Season),
                    &format!("8{number}"),
                ),
                episodes,
            },
        );
    }
    Series {
        title: title(
            Item::Collection(CollectionId::generate(), CollectionKind::Series),
            "42",
        ),
        seasons,
    }
}

async fn manager(
    db: &Arc<Database>,
    scheduler: &mut Scheduler,
    path: &std::path::Path,
) -> anyhow::Result<Arc<Manager>> {
    let metrics = crabber_http::Metrics::register(&mut crate::metrics::registry());
    let settings = serde_json::from_value(
        serde_json::json!({"url":"http://127.0.0.1:1","key":"fixture","complete":path}),
    )?;
    let client = usenet::Manager::register(db.clone(), Some(settings), &metrics, scheduler).await?;
    Ok(Manager::register(
        db.clone(),
        indexers::Settings::default(),
        &metrics,
        scheduler,
        None,
        client,
    )
    .await?)
}

#[tokio::test]
async fn scoped_refresh_after_restart_selects_only_new_episode_and_keeps_preferences()
-> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("db");
    let db = Arc::new(Database::open(&path).await?);
    let initial = db.import_series(show(1)).await?.unwrap();
    let season = initial.seasons[&1].title.item;
    let Item::Media(old, _) = initial.seasons[&1].episodes[0].1.item else {
        unreachable!()
    };
    let (_, mut scheduler) = setup(&db, Arc::new(|_| unreachable!()));
    let service = manager(&db, &mut scheduler, dir.path()).await?;
    let preferences = Preferences {
        quality: Quality::Uhd,
        availability: Availability::Strict,
        language: Some("es".into()),
    };
    let jobs = service
        .download(season, [old].into(), &preferences, "viewer")
        .await?;
    assert!(service.cancel(&jobs[0]).await?);
    db.close().await;

    let db = Arc::new(Database::open(&path).await?);
    let catalog = db.clone();
    let fetch: Arc<Fetch> = Arc::new(move |req| {
        let db = catalog.clone();
        Box::pin(async move {
            assert_eq!(req.source, Source::Skyhook);
            assert!(matches!(req.action,Action::Details(_,ref v) if v=="42"));
            let updated = db.import_series(show(2)).await?.unwrap();
            Ok(vec![ProviderResult::Stored(updated.title)])
        })
    });
    let (_, mut scheduler) = setup(&db, fetch);
    let _service = manager(&db, &mut scheduler, dir.path()).await?;
    let (stop, rx) = oneshot::channel();
    let worker = tokio::spawn(scheduler.run(rx));
    let TitleId::Collection(group) = season.id() else {
        unreachable!()
    };
    let key = timeout(Duration::from_secs(10), async {
        loop {
            for member in db.members(group).await? {
                if let TitleId::Media(id) = member.member
                    && id != old
                    && let Some(row) = db.selection(id).await?
                {
                    assert_eq!(row.requested_by.as_deref(), Some("viewer"));
                    return Ok::<_, anyhow::Error>(row.acquisition_id);
                }
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await??;
    stop.send(()).unwrap();
    worker.await?;

    let request: Download = serde_json::from_str(&db.acquisition(&key).await?.unwrap().request)?;
    assert_eq!(request.query.episode, Some(2));
    assert_eq!(request.quality, Quality::Uhd);
    assert!(request.availability == Availability::Strict);
    assert_eq!(request.language.as_deref(), Some("es"));
    assert!(db.selection(old).await?.is_none());
    assert_eq!(db.requests().await?, [key]);
    assert!(db.stop_additions(&group.to_string()).await?);
    db.import_series(show(3)).await?;
    assert!(
        !db.upcoming_jobs(30)
            .await?
            .iter()
            .any(|j| matches!(j.kind.as_str(), "series_refresh" | "episode_added"))
    );
    Ok(())
}

#[tokio::test]
async fn overlapping_series_and_season_share_refresh_and_respect_manual_removal()
-> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Arc::new(Database::open(&dir.path().join("db")).await?);
    let initial = db.import_series(show(1)).await?.unwrap();
    let series = initial.title.item;
    let season = initial.seasons[&1].title.item;
    let Item::Media(first, _) = initial.seasons[&1].episodes[0].1.item else {
        unreachable!()
    };
    let (_, mut scheduler) = setup(&db, Arc::new(|_| unreachable!()));
    let service = manager(&db, &mut scheduler, dir.path()).await?;
    let preferences = Preferences {
        quality: Quality::FullHd,
        availability: Availability::AcceptLower,
        language: None,
    };
    for (root, user) in [(series, "series"), (season, "season")] {
        service
            .download(root, [first].into(), &preferences, user)
            .await?;
    }
    let updated = db.import_series(show(2)).await?.unwrap();
    let next = updated.seasons[&1].episodes[1].1.item;
    let new_season = updated.seasons[&2].episodes[0].1.item;
    for (item, user) in [(next, "season"), (new_season, "series")] {
        let intent = db.addition(&item.id().to_string()).await?.unwrap();
        assert_eq!(intent.requested_by, user);
    }
    let Item::Media(second, _) = next else {
        unreachable!()
    };
    let jobs = service
        .download(next, [second].into(), &preferences, "manual")
        .await?;
    assert!(service.cancel(&jobs[0]).await?);
    db.import_series(show(2)).await?;
    assert!(db.addition(&second.to_string()).await?.is_none());
    assert!(db.selection(second).await?.is_none());

    assert!(db.stop_additions(&season.id().to_string()).await?);
    let jobs = db.upcoming_jobs(20).await?;
    assert_eq!(
        jobs.iter().filter(|j| j.kind == "series_refresh").count(),
        1
    );
    assert!(db.stop_additions(&series.id().to_string()).await?);
    assert!(db.addition(&new_season.id().to_string()).await?.is_none());
    assert!(db.selection(first).await?.is_some());
    Ok(())
}

#[tokio::test]
async fn retention_inherits_without_restarting_the_completion_timer() -> anyhow::Result<()> {
    use crate::configuration::Retention::{Balanced, KeepEverything, SaveSpace};
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("db");
    let db = Database::open(&path).await?;
    db.initialize_retention(KeepEverything).await?;
    let initial = db.import_series(show(1)).await?.unwrap();
    let series = initial.title.item.id().to_string();
    let season = initial.seasons[&1].title.item.id().to_string();
    let Item::Media(id, _) = initial.seasons[&1].episodes[0].1.item else {
        unreachable!()
    };
    let key = id.to_string();
    db.request_media("request", "{}", &[id]).await?;
    let mut file = crate::database::nzb::Title {
        id,
        season: Some(1),
        episode: Some(1),
        output: None,
        stamp: None,
    };
    db.reserve_nzb("one", std::slice::from_ref(&file)).await?;
    db.set_retention(&series, Some(Balanced)).await?;
    assert_eq!(db.retention_status(&key).await?.1, None);

    file.output = Some("one/video.mkv".into());
    file.stamp = Some("verified".into());
    db.update_nzb("one", "remote", "Completed", &[file]).await?;
    let deadline = db.retention_status(&key).await?.1.unwrap();
    db.set_retention(&season, Some(SaveSpace)).await?;
    assert_eq!(
        db.retention_status(&key).await?.1,
        Some(deadline - 60 * 86400)
    );
    db.set_retention(&key, Some(KeepEverything)).await?;
    db.close().await;

    let db = Database::open(&path).await?;
    db.initialize_retention(SaveSpace).await?;
    assert_eq!(db.retention_status(&key).await?.1, None);
    db.set_retention(&key, None).await?;
    db.set_retention(&season, None).await?;
    assert_eq!(db.retention_status(&key).await?.1, Some(deadline));
    assert!(db.remove_nzb("one", &[id], None).await?);
    assert_eq!(db.retention_status(&key).await?.1, None);
    Ok(())
}
