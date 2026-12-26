mod fixture;

use super::*;
use crate::torrents::settings::Mapping;
use anyhow::Context;
use std::time::Duration;
use tokio::{sync::oneshot, time::timeout};

#[tokio::test]
#[ignore = "requires Docker and Linux containers"]
async fn docker_torrent_lifecycle() -> anyhow::Result<()> {
    let fixture = fixture::Fixture::start()?;
    let client = fixture.client().await?;
    let root = fixture.directory.path();
    let media = fixture.media.path();
    let paths = Mapping {
        local: media.to_str().unwrap().into(),
        remote: fixture.remote.clone(),
    };
    let path = root.join("db");
    let db = Arc::new(Database::open(&path).await?);
    let ids = [episode(&db).await?, episode(&db).await?];
    let metadata = client
        .inspect_file(fixture::torrent())
        .await
        .context("inspect")?;
    assert!(client.lookup(metadata.hash()).await?.is_none());
    let hash = metadata.hash().to_owned();
    let mut runner = scheduler(&db);
    let manager = Manager::register(
        db.clone(),
        Some(client.clone()),
        &mut runner,
        Some(paths.clone()),
    )
    .await?
    .unwrap();
    let (mut source, _) = crate::acquisition::tests::source(
        "torznab",
        fixture::torrent(),
        "Fixture.S01.1080p.WEB-DL",
    )
    .await?;
    source.media = Some(paths.local.clone());
    let (transfer_id, selection) = crate::acquisition::tests::acquire(
        &db,
        &mut runner,
        source,
        &ids,
        Some(manager.clone()),
        None,
    )
    .await?;
    let job = db.torrent(&hash).await?.unwrap();
    assert_eq!(job.id, transfer_id);
    let (stop, rx) = oneshot::channel();
    let worker = tokio::spawn(runner.run(rx));
    timeout(Duration::from_secs(60), watch(&manager, ids[0], &job.id))
        .await
        .context("waiting for progress")??;
    assert!(client.lookup(&hash).await?.unwrap().has_tag(TAG));

    let job = reacquire(&manager, &client, &db, &job).await?;
    timeout(Duration::from_secs(60), watch(&manager, ids[0], &job.id))
        .await
        .context("waiting for reacquired pack")??;

    let pack = media.join("shows/Pack");
    for (name, byte) in [("S01E01.mkv", 1), ("S01E02.mkv", 2)] {
        assert_eq!(std::fs::read(pack.join(name))?, vec![byte; 16384]);
    }
    assert!(!pack.join("sample.mkv").exists());
    let unrelated = pack.join("keep.txt");
    std::fs::write(&unrelated, b"keep")?;
    assert_eq!(manager.removal_preview(&job.id).await?, ids);
    assert!(matches!(
        manager.remove(&job.id, &ids[..1]).await,
        Err(Error::Confirmation)
    ));

    // Stop before confirmation so only a new scheduler can execute cleanup.
    stop.send(()).unwrap();
    worker.await?;
    crate::acquisition::tests::rpc::remove(&selection, &job.id, &ids).await?;
    drop(selection);
    drop(manager);
    db.close().await;

    let db = Arc::new(Database::open(&path).await?);
    let mut runner = scheduler(&db);
    let manager = Manager::register(db.clone(), Some(client.clone()), &mut runner, Some(paths))
        .await?
        .unwrap();
    let (stop, rx) = oneshot::channel();
    let worker = tokio::spawn(runner.run(rx));
    timeout(Duration::from_secs(45), async {
        while db.torrent(&hash).await?.is_some() {
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        Ok::<_, sqlx::Error>(())
    })
    .await
    .context("waiting for cleanup")??;
    stop.send(()).unwrap();
    worker.await?;

    assert!(client.lookup(&hash).await?.is_none());
    assert!(!pack.join("S01E01.mkv").exists());
    assert!(!pack.join("S01E02.mkv").exists());
    assert_eq!(std::fs::read(unrelated)?, b"keep");
    for id in ids {
        assert!(!manager.wanted_without_transfer(id).await?);
    }
    db.close().await;
    Ok(())
}

async fn watch(manager: &Manager, title: MediaId, id: &str) -> anyhow::Result<()> {
    use crate::rpc::{
        messages::crabber::v1::WatchDownloadsRequest, services::crabber::v1::DownloadServiceClient,
    };
    use connectrpc::client::{ClientConfig, ServiceTransport};

    let (_stop, shutdown) = tokio::sync::watch::channel(());
    let app = crate::rpc::routes(shutdown).layer(axum::Extension(manager.clone()));
    let rpc = DownloadServiceClient::new(
        ServiceTransport::new(app),
        ClientConfig::new("http://localhost".parse()?),
    );
    let mut stream = rpc
        .watch_downloads(WatchDownloadsRequest {
            media_id: Some(title.to_string()),
            ..Default::default()
        })
        .await?;

    while let Some(message) = stream.message().await? {
        let snapshot = message.to_owned_message();
        if let Some(download) = snapshot.downloads.first()
            && download.progress.is_set()
        {
            assert_eq!(download.id, id);
            let progress = &download.progress;
            eprintln!("{} {} bytes left", progress.state, progress.remaining_bytes);
            if progress.state.ends_with("UP") {
                assert_eq!(progress.remaining_bytes, 0);
                assert_eq!(progress.size_bytes, 32768);
                return Ok(());
            }
        }
    }
    anyhow::bail!("progress stream closed early")
}

async fn reacquire(
    manager: &Manager,
    client: &Client,
    db: &Database,
    job: &Job,
) -> anyhow::Result<Job> {
    let hash = &job.hash;
    // Simulate an external client deletion while the whole pack remains wanted.
    let manifest = client.manifest(hash).await?;
    match client.remove(&manifest, destination(job)).await {
        Ok(()) | Err(qbittorrent::Error::Unconfirmed) => {}
        Err(error) => return Err(error.into()),
    }
    timeout(Duration::from_secs(60), async {
        loop {
            if let Some(new) = db.torrent(hash).await?
                && new.id != job.id
            {
                return Ok::<_, anyhow::Error>(new);
            }
            manager.refresh(hash).await?;
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    })
    .await
    .context("waiting for reacquisition")?
}
