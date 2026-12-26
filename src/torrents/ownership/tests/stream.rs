use std::time::Duration;

use connectrpc::client::{ClientConfig, ServiceTransport};
use tokio::{
    sync::{oneshot, watch},
    time::timeout,
};

use super::*;
use crate::rpc::{
    messages::crabber::v1::WatchDownloadsRequest, services::crabber::v1::DownloadServiceClient,
};

#[tokio::test]
async fn stream_delivers_pack_completion_and_replays_it_on_reconnect() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Arc::new(Database::open(&dir.path().join("db")).await?);
    let first = episode(&db).await?;
    let second = episode(&db).await?;
    let (job, files) = plan(first, second)?.record("/data")?;
    db.reserve_torrent(&job, &files).await?;
    db.advance_torrent(&job, Stage::Managed).await?;

    let (client, _) = fixture(job.incomplete).await?;
    let mut runner = scheduler(&db);
    let manager = Manager::register(db.clone(), Some(client), &mut runner, None)
        .await?
        .unwrap();
    let (stop_streams, shutdown) = watch::channel(());
    let app = crate::rpc::routes(shutdown).layer(axum::Extension(manager));
    let rpc = DownloadServiceClient::new(
        ServiceTransport::new(app),
        ClientConfig::new("http://localhost".parse()?),
    );

    let request = WatchDownloadsRequest {
        media_id: Some(first.to_string()),
        ..Default::default()
    };
    let mut stream = rpc.watch_downloads(request).await?;
    let initial = stream.message().await?.unwrap().to_owned_message();
    assert_eq!(initial.downloads.len(), 1);
    assert!(!initial.downloads[0].progress.is_set());

    let (stop, rx) = oneshot::channel();
    let worker = tokio::spawn(runner.run(rx));
    let completed = timeout(Duration::from_secs(5), stream.message())
        .await??
        .unwrap()
        .to_owned_message();
    let pack = &completed.downloads[0];
    assert_eq!(pack.id, job.id);
    assert_eq!(pack.media_ids, [second.to_string(), first.to_string()]);
    assert_eq!(pack.progress.state, "stalledUP");
    assert_eq!(pack.progress.size_bytes, 20);
    assert_eq!(pack.progress.remaining_bytes, 0);
    drop(stream);

    let mut resumed = rpc
        .watch_downloads(WatchDownloadsRequest::default())
        .await?;
    assert_eq!(
        resumed.message().await?.unwrap().to_owned_message(),
        completed
    );
    stop_streams.send(())?;
    assert!(
        timeout(Duration::from_secs(1), resumed.message())
            .await??
            .is_none()
    );
    stop.send(()).unwrap();
    worker.await?;
    db.close().await;
    Ok(())
}
