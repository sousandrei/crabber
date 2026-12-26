use super::*;
use crate::{
    database::nzb,
    media::{Audience, Item, MediaKind, Metadata, Title},
    scheduler::SchedulerMetrics,
};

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
