use super::*;
use crate::{
    library::Library,
    media::{Audience, ExternalId, Item, MediaKind, Metadata, Title, TitleId},
};
use serde_json::json;

#[tokio::test]
async fn existing_episode_splits_a_pack_without_claiming_an_existing_file() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Arc::new(Database::open(&dir.path().join("db")).await?);
    let mut registry = crate::metrics::registry();
    let mut scheduler = Scheduler::new(
        db.clone(),
        crate::scheduler::SchedulerMetrics::register(&mut registry),
    );
    let metrics = crabber_http::Metrics::register(&mut registry);

    let item = "64828a57069d4864936acb8b0af5140e";
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("http://{}/jf", listener.local_addr()?);
    let routes = crate::library::tests::account_fixture(&db, Arc::default())
        .await?
        .route(
            "/jf/Items",
            get(move || async move {
                json!({"TotalRecordCount":1,"Items":[{
                "Type":"Episode","Id":item,"ProviderIds":{"Tvdb":"42"},"Path":"/unmanaged/video.mkv"
            }]}).to_string()
            }),
        );
    tokio::spawn(axum::serve(listener, routes).into_future());

    let settings =
        serde_json::from_value(json!({"url":url,"public_url":"https://player.test/base"}))?;
    Library::register(&db, Some(settings), None, &metrics, &mut scheduler).await?;
    let library = db.library.get().unwrap();
    let titles = [MediaId::generate(), MediaId::generate()];
    for (id, provider) in titles.into_iter().zip(["42", "43"]) {
        db.resolve_or_insert(&Title {
            item: Item::Media(id, MediaKind::Episode),
            audience: Audience::General,
            anime: false,
            metadata: Metadata {
                title: "Same title".into(),
                ..Default::default()
            },
            external_ids: [ExternalId::new("tvdb", provider)?].into(),
        })
        .await?;
    }

    let manager = Manager::register(
        db.clone(),
        indexers::Settings::default(),
        &metrics,
        &mut scheduler,
        None,
        None,
    )
    .await?;
    let request = request(&titles);
    assert!(
        db.select_media(
            &[crate::database::acquisition::Pending {
                id: "group".into(),
                spec: serde_json::to_string(&request)?,
                titles: titles.to_vec()
            }],
            Some("viewer")
        )
        .await?
    );
    manager.reconcile("group").await?;
    let group = manager.status("group").await?.unwrap();
    assert_eq!(group.episodes.len(), 2);
    for title in &titles {
        assert_eq!(
            db.selection(*title).await?.unwrap().requested_by.as_deref(),
            Some("viewer")
        );
    }
    let child = &group.episodes[&1];
    manager.reconcile(child).await?;
    assert!(db.current_transfer(child).await?.is_none());
    assert!(db.wanted_without_transfer(titles[0]).await?);

    let watch = library
        .lookup(&db, TitleId::Media(titles[0]), None)
        .await?
        .unwrap();
    assert_eq!(
        watch,
        format!("https://player.test/base/web/index.html#/details?id={item}&serverId=test")
    );
    assert!(
        library
            .lookup(&db, TitleId::Media(titles[1]), Some("/unmanaged/video.mkv"))
            .await?
            .is_none()
    );
    assert!(manager.cancel("group").await?);
    assert!(db.jellyfin_item(TitleId::Media(titles[0])).await?.is_some());
    Ok(())
}
