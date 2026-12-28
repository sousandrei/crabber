use super::*;
use crate::{
    media::{Audience, CollectionId, CollectionKind, Item, MediaKind, Membership, Title},
    rpc::{messages::crabber::v1 as api, services::crabber::v1::SelectionServiceClient},
};
use buffa::MessageView as _;
use connectrpc::client::{ClientConfig, ServiceTransport};

pub(crate) type Client = SelectionServiceClient<ServiceTransport<Router>>;

async fn season(db: &Database, ids: &[MediaId]) -> anyhow::Result<String> {
    let series = Item::Collection(CollectionId::generate(), CollectionKind::Series);
    let season = Item::Collection(CollectionId::generate(), CollectionKind::Season);
    for item in [series, season] {
        db.resolve_or_insert(&Title {
            item,
            audience: Audience::General,
            anime: false,
            metadata: crate::media::Metadata {
                title: "Fixture".into(),
                ..Default::default()
            },
            external_ids: std::collections::BTreeSet::new(),
        })
        .await?;
    }
    db.set_membership(Membership::new(series, season, Some(1))?)
        .await?;
    for (number, id) in (1..).zip(ids) {
        db.set_membership(Membership::new(
            season,
            Item::Media(*id, MediaKind::Episode),
            Some(number),
        )?)
        .await?;
    }
    Ok(season.id().to_string())
}

async fn viewer(metrics: &crabber_http::Metrics) -> anyhow::Result<crate::library::Identity> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let server =
        jellyfin::Server::new(&format!("http://{}", listener.local_addr()?), None, metrics)?;
    let app=Router::new()
        .route("/System/Info/Public",get(||async{r#"{"Id":"test"}"#}))
        .route("/Users/AuthenticateByName",axum::routing::post(||async{r#"{"ServerId":"test","User":{"Id":"viewer","Policy":{"IsAdministrator":false}},"AccessToken":"local"}"#}));
    let task = tokio::spawn(axum::serve(listener, app).into_future());
    let login = server.login("test", "viewer", "local").await?;
    task.abort();
    Ok(crate::library::Identity {
        session: "local".into(),
        username: "viewer".into(),
        user_id: login.user_id.clone(),
        administrator: login.administrator,
        login: Arc::new(login),
    })
}

pub(super) async fn download(
    manager: &Arc<Manager>,
    scheduler: &mut Scheduler,
    metrics: &crabber_http::Metrics,
    ids: &[MediaId],
) -> anyhow::Result<(String, Client)> {
    let db = manager.db.clone();
    let id = season(&db, ids).await?;
    let discovery = crate::discovery::Discovery::register(db.clone(), scheduler, metrics, None)?;
    let (_stop, rx) = tokio::sync::watch::channel(());
    let app = crate::rpc::routes(rx)
        .layer(axum::Extension(manager.clone()))
        .layer(axum::Extension(discovery))
        .layer(axum::Extension(db));
    let client = |app| {
        Client::new(
            ServiceTransport::new(app),
            ClientConfig::new("http://localhost".parse().unwrap()),
        )
    };
    let request = api::DownloadRequest {
        id: id.clone(),
        ..Default::default()
    };
    assert!(client(app.clone()).download(request.clone()).await.is_err());
    let rpc = client(app.layer(axum::Extension(viewer(metrics).await?)));
    let download = rpc
        .download(request.clone())
        .await?
        .view()
        .to_owned_message()?;
    let key = download.acquisition_ids[0].clone();
    let defaults = rpc
        .get_request_defaults(api::GetRequestDefaultsRequest::default())
        .await?;
    assert_eq!(
        defaults.view().fallback.as_known(),
        Some(api::Fallback::AcceptLower)
    );
    let mut page = api::ListSelectionsRequest {
        limit: 1,
        ..Default::default()
    };
    let mut seen = std::collections::BTreeSet::new();
    loop {
        let response = rpc
            .list_selections(page.clone())
            .await?
            .view()
            .to_owned_message()?;
        assert_eq!(response.selections.len(), 1);
        assert!(seen.insert(response.selections[0].id.clone()));
        let Some(next) = response.next_after_id else {
            break;
        };
        page.after_id = next;
    }
    assert_eq!(seen.len(), ids.len() + 1);

    // The raw selection spans multiple pages but belongs to one series.
    let library = rpc
        .list_library(api::ListLibraryRequest::default())
        .await?
        .view()
        .to_owned_message()?;
    assert_eq!(library.entries.len(), 1);
    let entry = &library.entries[0];
    assert!(entry.following);
    assert_eq!(entry.media_ids.len(), ids.len());
    assert_eq!(entry.title.kind.as_known(), Some(api::TitleKind::Series));
    assert_ne!(entry.title.id.as_ref(), Some(&id));

    verify_series(&rpc, entry, &id, ids.len()).await?;

    let duplicate = rpc.download(request.clone()).await?;
    assert_eq!(duplicate.view().acquisition_ids.len(), 0);
    let selection = rpc
        .get_selection(api::GetSelectionRequest {
            id,
            ..Default::default()
        })
        .await?
        .view()
        .to_owned_message()?;
    assert_eq!(selection.future_requested_by.as_deref(), Some("viewer"));
    assert_eq!(selection.selected.len(), ids.len());
    assert!(
        selection
            .selected
            .iter()
            .all(|s| s.requested_by.as_deref() == Some("viewer")
                && s.affected_media_ids.len() == ids.len())
    );

    rpc.cancel(api::CancelRequest {
        acquisition_id: key,
        ..Default::default()
    })
    .await?;
    let new = rpc.download(request).await?.view().to_owned_message()?;
    Ok((new.acquisition_ids[0].clone(), rpc))
}

pub(crate) async fn stop_empty_season(
    client: &Client,
    series: CollectionId,
    season: CollectionId,
) -> anyhow::Result<()> {
    let request = api::GetSelectionRequest {
        id: series.to_string(),
        ..Default::default()
    };
    let before = client
        .get_selection(request.clone())
        .await?
        .view()
        .to_owned_message()?;
    assert_eq!(before.selected, []);
    assert_eq!(before.future_season_ids, [season.to_string()]);

    client
        .cancel(api::CancelRequest {
            collection_id: Some(season.to_string()),
            ..Default::default()
        })
        .await?;
    let after = client
        .get_selection(request)
        .await?
        .view()
        .to_owned_message()?;
    assert_eq!(after.future_season_ids, Vec::<String>::new());
    Ok(())
}

pub(crate) async fn remove(rpc: &Client, job: &str, ids: &[MediaId]) -> anyhow::Result<()> {
    let mut request = api::DeleteRequest {
        download_id: "stale".into(),
        confirmed_media_ids: ids.iter().map(ToString::to_string).collect(),
        ..Default::default()
    };
    assert!(rpc.delete(request.clone()).await.is_err());
    request.download_id = job.into();
    if ids.len() > 1 {
        let mut partial = request.clone();
        partial.confirmed_media_ids.pop();
        assert!(rpc.delete(partial).await.is_err());
    }
    rpc.delete(request).await?;
    Ok(())
}
async fn fixture<const N: usize>(
    archive: bool,
) -> anyhow::Result<(
    tempfile::TempDir,
    Arc<Manager>,
    Scheduler,
    crabber_http::Metrics,
    [MediaId; N],
)> {
    let dir = tempfile::tempdir()?;
    let db = Arc::new(Database::open(&dir.path().join("db")).await?);
    let mut registry = crate::metrics::registry();
    let mut scheduler = Scheduler::new(
        db.clone(),
        crate::scheduler::SchedulerMetrics::register(&mut registry),
    );
    let metrics = crabber_http::Metrics::register(&mut registry);
    let (url, indexers) = if archive {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let url = format!("http://{}", listener.local_addr()?);
        let route = axum::routing::post(|body: String| async move {
            if body.contains("addfile") {
                r#"{"status":true,"nzo_ids":["SABnzbd_nzo_43"]}"#
            } else {
                r#"{"queue":{"slots":[]}}"#
            }
        });
        tokio::spawn(axum::serve(listener, Router::new().route("/api", route)).into_future());
        let data =
            b"<nzb><file><segments><segment bytes='10'>msg</segment></segments></file></nzb>";
        (
            url,
            source("nzbgeek", data.to_vec(), "Fixture.S01.1080p.WEB-DL")
                .await?
                .0,
        )
    } else {
        (
            "http://127.0.0.1:1".to_owned(),
            indexers::Settings::default(),
        )
    };
    let settings =
        serde_json::from_value(serde_json::json!({"url":url,"key":"local","complete":dir.path()}))?;
    let client =
        usenet::Manager::register(db.clone(), Some(settings), &metrics, &mut scheduler).await?;
    let manager =
        Manager::register(db.clone(), indexers, &metrics, &mut scheduler, None, client).await?;
    let ids = std::array::from_fn(|_| MediaId::generate());
    for id in ids {
        db.resolve_or_insert(&Title {
            item: Item::Media(id, MediaKind::Episode),
            audience: Audience::General,
            anime: false,
            metadata: crate::media::Metadata {
                title: "Episode".into(),
                ..Default::default()
            },
            external_ids: std::collections::BTreeSet::new(),
        })
        .await?;
    }
    Ok((dir, manager, scheduler, metrics, ids))
}

#[tokio::test]
async fn selecting_a_season_after_its_pilot_only_searches_missing_episodes_on_usenet()
-> anyhow::Result<()> {
    let (_dir, manager, _scheduler, _metrics, ids) = fixture::<3>(false).await?;
    let db = &manager.db;
    let parent = season(db, &ids).await?;
    let preferences = crate::acquisition::Preferences {
        quality: Quality::FullHd,
        availability: Availability::AcceptLower,
        language: None,
    };
    let pilot = manager
        .download(
            Item::Media(ids[0], MediaKind::Episode),
            [ids[0]].into(),
            &preferences,
            "viewer",
        )
        .await?;
    let jobs = manager
        .download(
            Item::Collection(parent.parse()?, CollectionKind::Season),
            ids.into(),
            &preferences,
            "viewer",
        )
        .await?;
    assert_eq!(jobs.len(), 1);
    assert!(db.partial_season(&jobs[0]).await?);
    manager.reconcile(&jobs[0]).await?;
    assert_eq!(db.request_for(ids[0]).await?.as_ref(), pilot.first());
    for (number, id) in [(2, ids[1]), (3, ids[2])] {
        let key = db.request_for(id).await?.unwrap();
        let spec: Request = serde_json::from_str(&db.acquisition(&key).await?.unwrap().request)?;
        assert_eq!(spec.query.episode, Some(number));
        assert_eq!(spec.titles, [(id, Some(number))]);
    }
    Ok(())
}

#[tokio::test]
async fn shared_selection_is_idempotent_and_cancellable() -> anyhow::Result<()> {
    let (_dir, manager, mut scheduler, metrics, ids) = fixture::<2>(false).await?;
    let db = &manager.db;
    let (key, _) = download(&manager, &mut scheduler, &metrics, &ids).await?;
    assert!(!db.partial_season(&key).await?);
    let spec: Request = serde_json::from_str(&db.acquisition(&key).await?.unwrap().request)?;
    assert_eq!(spec.titles, [(ids[0], Some(1)), (ids[1], Some(2))]);
    assert_eq!(spec.query.season, Some(1));

    let title = crate::media::TitleId::Media(ids[1]);
    let mut metadata = db.title(title).await?.unwrap().metadata;
    let tomorrow = OffsetDateTime::now_utc().date().next_day().unwrap();
    metadata.releases.aired = Some(tomorrow);
    db.update_metadata(title, &metadata).await?;
    manager.reconcile(&key).await?;
    let child = db.request_for(ids[1]).await?.unwrap();
    assert_ne!(child, db.request_for(ids[0]).await?.unwrap());
    manager.reconcile(&child).await?;
    let due = tomorrow.midnight().assume_utc().unix_timestamp();
    let pending = db
        .upcoming_jobs(20)
        .await?
        .into_iter()
        .find(|job| job.scope == child)
        .unwrap();
    assert_eq!(pending.next_run, due);

    metadata.releases.aired = Some(OffsetDateTime::now_utc().date());
    db.update_metadata(title, &metadata).await?;
    let corrected = db
        .upcoming_jobs(20)
        .await?
        .into_iter()
        .find(|job| job.scope == child)
        .unwrap();
    assert!(corrected.next_run < due);
    assert_ne!(corrected.revision, pending.revision);
    assert!(!db.defer_episode(&child).await?);
    db.finish_job(pending.revision, None).await?;
    assert!(
        db.upcoming_jobs(20)
            .await?
            .iter()
            .any(|j| j.revision == corrected.revision)
    );
    Ok(())
}
#[tokio::test]
async fn season_archive_swaps_only_after_all_files_are_verified() -> anyhow::Result<()> {
    use crate::database::nzb::Title as Output;
    let (_dir, manager, _scheduler, _metrics, ids) = fixture::<3>(true).await?;
    let db = &manager.db;
    let parent = season(db, &ids).await?;
    let preferences = crate::acquisition::Preferences {
        quality: Quality::FullHd,
        availability: Availability::AcceptLower,
        language: None,
    };
    manager
        .download(
            Item::Media(ids[0], MediaKind::Episode),
            [ids[0]].into(),
            &preferences,
            "viewer",
        )
        .await?;
    let original = Output {
        id: ids[0],
        season: Some(1),
        episode: Some(1),
        output: Some("pilot.mkv".into()),
        stamp: Some("original".into()),
    };
    assert!(
        db.reserve_nzb("pilot", std::slice::from_ref(&original))
            .await?
    );
    db.update_nzb("pilot", "first", "Completed", &[original])
        .await?;

    let jobs = manager
        .download(
            Item::Collection(parent.parse()?, CollectionKind::Season),
            ids.into(),
            &preferences,
            "viewer",
        )
        .await?;
    let key = &jobs[0];
    manager.reconcile(key).await?;
    let pack = db
        .current_transfer(key)
        .await?
        .expect("season archive submitted")
        .id;
    let archive = pack.as_str();
    assert_eq!(db.nzb_titles(archive).await?.len(), 2);
    let mut verified = db.verification_titles(archive).await?;
    assert_eq!(verified.len(), 3);
    for title in &mut verified {
        title.output = Some(format!("{}.mkv", title.id));
        title.stamp = Some("verified".into());
    }
    assert!(
        db.update_nzb(archive, "SABnzbd_nzo_43", "Completed", &verified[..2])
            .await
            .is_err()
    );
    assert!(!db.nzb_job("pilot").await?.unwrap().removing);
    assert_eq!(db.download_scope(ids[0]).await?.unwrap().id, "pilot");

    db.update_nzb(archive, "SABnzbd_nzo_43", "Completed", &verified)
        .await?;
    assert!(db.nzb_job("pilot").await?.unwrap().removing);
    assert_eq!(
        db.nzb_titles("pilot").await?[0].stamp.as_deref(),
        Some("original")
    );
    db.finish_nzb("pilot").await?;
    for id in ids {
        assert_eq!(db.request_for(id).await?.as_ref(), Some(key));
        let scope = db.download_scope(id).await?.unwrap();
        assert_eq!(scope.id, archive);
        assert_eq!(scope.titles.len(), 3);
    }
    Ok(())
}
#[tokio::test]
async fn narrowing_a_pack_keeps_the_chosen_episode_requested_through_cleanup() -> anyhow::Result<()>
{
    use crate::database::nzb::Title as Output;
    let (_dir, manager, mut scheduler, metrics, ids) = fixture::<3>(false).await?;
    let db = &manager.db;
    let (key, rpc) = download(&manager, &mut scheduler, &metrics, &ids).await?;
    let files = ids
        .iter()
        .zip(1..)
        .map(|(id, number)| Output {
            id: *id,
            season: Some(1),
            episode: Some(number),
            output: None,
            stamp: None,
        })
        .collect::<Vec<_>>();
    assert!(db.reserve_nzb("pack", &files).await?);
    db.update_nzb("pack", "remote", "Queued", &[]).await?;

    let mut request = api::NarrowSelectionRequest {
        acquisition_id: key,
        download_id: Some("pack".into()),
        confirmed_media_ids: ids.iter().map(ToString::to_string).collect(),
        retained_media_ids: vec![ids[2].to_string()],
        ..Default::default()
    };
    request.confirmed_media_ids.pop();
    assert!(rpc.narrow_selection(request.clone()).await.is_err());
    assert!(!db.nzb_job("pack").await?.unwrap().removing);
    request.confirmed_media_ids.push(ids[2].to_string());
    rpc.narrow_selection(request.clone()).await?;
    assert!(rpc.narrow_selection(request).await.is_err());
    assert!(db.nzb_job("pack").await?.unwrap().removing);
    assert!(db.request_for(ids[0]).await?.is_none());
    assert!(db.request_for(ids[1]).await?.is_none());
    let next = db.request_for(ids[2]).await?.unwrap();
    let spec: Request = serde_json::from_str(&db.acquisition(&next).await?.unwrap().request)?;
    assert_eq!(spec.titles, [(ids[2], Some(3))]);
    assert_eq!(spec.query.episode, Some(3));
    assert!(!spec.allow_pack);
    assert!(db.download_scope(ids[2]).await?.is_none());
    db.finish_nzb("pack").await?;
    assert!(
        db.upcoming_jobs(100)
            .await?
            .iter()
            .any(|job| job.scope == next)
    );
    Ok(())
}

async fn verify_series(
    rpc: &Client,
    entry: &api::LibraryEntry,
    season: &str,
    count: usize,
) -> anyhow::Result<()> {
    let parent = rpc
        .get_selection(api::GetSelectionRequest {
            id: entry.title.id.clone().unwrap(),
            ..Default::default()
        })
        .await?
        .view()
        .to_owned_message()?;
    assert_eq!(parent.future_season_ids, [season]);
    assert!(parent.future_requested_by.is_none());

    let activity = rpc
        .list_activity(api::ListActivityRequest::default())
        .await?
        .view()
        .to_owned_message()?;
    assert_eq!(activity.units.len(), count);
    for (number, unit) in (1..).zip(&activity.units) {
        assert_eq!(unit.title.id, entry.title.id);
        assert_eq!((unit.season, unit.episode), (Some(1), Some(number)));
        assert!(!unit.submitted);
    }

    Ok(())
}
