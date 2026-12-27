use super::{routes, watch};
use connectrpc::{
    ErrorCode,
    client::{ClientConfig, ServiceTransport},
};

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
