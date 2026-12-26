use super::*;
use crate::database::recovery::Checkpoint;

#[tokio::test]
async fn restarted_stall_reannounces_once_then_preserves_the_original_transfer()
-> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("db");
    let db = Database::open(&path).await?;
    let (job, files) = plan(episode(&db).await?, episode(&db).await?)?.record("/data")?;
    db.reserve_torrent(&job, &files).await?;
    db.advance_torrent(&job, Stage::Managed).await?;
    db.save_checkpoint(
        &job.id,
        &Checkpoint {
            remaining: 10,
            idle_seconds: 7200,
            ..Checkpoint::default()
        },
    )
    .await?;
    db.close().await;

    let t = json!({"hash":HASH,"state":"stalledDL","save_path":job.completed,
        "download_path":job.incomplete,"auto_tmm":false,"tags":"crabber",
        "amount_left":10,"size":20,"progress":0.5,"eta":0,"dlspeed":0});
    let sync = json!({"rid":1,"full_update":true,"torrents":{(HASH):t}}).to_string();
    let (tx, mut actions) = tokio::sync::mpsc::channel(4);
    let routes = Router::new()
        .route("/api/v2/sync/maindata", get(async move || sync))
        .route(
            "/api/v2/torrents/info",
            get(move || async move { json!([t]).to_string() }),
        )
        .route(
            "/api/v2/torrents/{action}",
            post(move |uri: axum::http::Uri, body: String| async move {
                tx.try_send((uri.path().to_owned(), body)).unwrap();
            }),
        );

    let db = Arc::new(Database::open(&path).await?);
    let mut runner = scheduler(&db);
    let manager = Manager::register(db.clone(), Some(serve(routes).await?), &mut runner, None)
        .await?
        .unwrap();
    let mut viewer = manager.observe(View::Downloads).await?;
    let (stop, rx) = tokio::sync::oneshot::channel();
    let worker = tokio::spawn(runner.run(rx));
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while let Some(snapshot) = viewer.next_snapshot().await {
            if let Some(p) = snapshot.downloads[0].progress.as_ref()
                && p.next_retry_at.is_some()
            {
                assert!(!p.needs_replacement);
                return;
            }
        }
        panic!("lost recovery stream")
    })
    .await?;
    stop.send(()).unwrap();
    worker.await?;

    assert_eq!(
        actions.try_recv()?,
        (
            "/api/v2/torrents/reannounce".into(),
            format!("hashes={HASH}")
        )
    );
    assert!(actions.try_recv().is_err());
    assert_eq!(db.torrent_checkpoint(&job.id).await?.unwrap().attempts, 1);
    assert_eq!(db.torrent(HASH).await?.unwrap().id, job.id);
    db.close().await;
    Ok(())
}
