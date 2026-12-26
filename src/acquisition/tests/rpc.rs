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
        user_id: login.user_id.clone(),
        administrator: login.administrator,
        login: Some(Arc::new(login)),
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
#[tokio::test]
async fn shared_selection_is_idempotent_and_cancellable() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Arc::new(Database::open(&dir.path().join("db")).await?);
    let mut registry = crate::metrics::registry();
    let mut scheduler = Scheduler::new(
        db.clone(),
        crate::scheduler::SchedulerMetrics::register(&mut registry),
    );
    let metrics = crabber_http::Metrics::register(&mut registry);
    let settings = serde_json::from_value(
        serde_json::json!({"url":"http://127.0.0.1:1","key":"local","complete":dir.path()}),
    )?;
    let client =
        usenet::Manager::register(db.clone(), Some(settings), &metrics, &mut scheduler).await?;
    let manager = Manager::register(
        db.clone(),
        indexers::Settings::default(),
        &metrics,
        &mut scheduler,
        None,
        client,
    )
    .await?;
    let ids = [MediaId::generate(), MediaId::generate()];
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
    let (key, _) = download(&manager, &mut scheduler, &metrics, &ids).await?;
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
