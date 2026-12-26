use std::time::Duration;

use connectrpc::{
    ErrorCode,
    client::{ClientConfig, ServiceTransport},
};
use tokio::time::timeout;

use super::{
    messages::crabber::v1::{GetSystemInfoRequest, WatchSystemInfoRequest},
    services::crabber::v1::SystemServiceClient,
    *,
};

fn client() -> (
    watch::Sender<()>,
    SystemServiceClient<ServiceTransport<Router>>,
) {
    let (stop, shutdown) = watch::channel(());
    let transport = ServiceTransport::new(routes(shutdown));
    let config = ClientConfig::new("http://localhost".parse().unwrap());
    (stop, SystemServiceClient::new(transport, config))
}

#[tokio::test(start_paused = true)]
async fn generated_client_reads_protobuf_and_shutdown_ends_idle_streams() -> anyhow::Result<()> {
    let (stop, client) = client();
    let response = client
        .get_system_info(GetSystemInfoRequest::default())
        .await?;
    assert_eq!(response.view().info.version, env!("CARGO_PKG_VERSION"));

    let mut updates = client
        .watch_system_info(WatchSystemInfoRequest::default())
        .await?;
    let first = updates.message().await?.unwrap();
    assert_eq!(first.to_owned_message().info.uptime_seconds, 0);
    let next = updates.message().await?.unwrap();
    assert_eq!(next.to_owned_message().info.uptime_seconds, 5);

    stop.send(())?;
    assert!(
        timeout(Duration::from_secs(1), updates.message())
            .await??
            .is_none()
    );
    Ok(())
}

#[tokio::test]
async fn invalid_intervals_return_a_connect_error() {
    let (_stop, client) = client();
    for seconds in [0, 61] {
        let request = WatchSystemInfoRequest {
            interval_seconds: Some(seconds),
            ..Default::default()
        };
        let error = match client.watch_system_info(request).await {
            Err(error) => error,
            Ok(mut stream) => stream.message().await.err().unwrap(),
        };
        assert_eq!(error.code, ErrorCode::InvalidArgument);
    }
}

#[tokio::test]
async fn download_stream_rejects_bad_ids_and_missing_configuration() {
    use super::{
        messages::crabber::v1::WatchDownloadsRequest, services::crabber::v1::DownloadServiceClient,
    };

    let (_stop, shutdown) = watch::channel(());
    let transport = ServiceTransport::new(routes(shutdown));
    let config = ClientConfig::new("http://localhost".parse().unwrap());
    let rpc = DownloadServiceClient::new(transport, config);

    for (media_id, expected) in [
        (Some("invalid".to_owned()), ErrorCode::InvalidArgument),
        (None, ErrorCode::Unavailable),
    ] {
        let request = WatchDownloadsRequest {
            media_id,
            ..Default::default()
        };
        let error = match rpc.watch_downloads(request).await {
            Err(error) => error,
            Ok(mut stream) => stream.message().await.err().unwrap(),
        };
        assert_eq!(error.code, expected);
    }
}
