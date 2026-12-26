use connectrpc::{
    ConnectError, Encodable, RequestContext, Response, ServiceRequest, ServiceResult, ServiceStream,
};
use futures_util::stream;
use tokio::sync::watch;

use super::{messages::crabber::v1 as api, services::crabber::v1::DownloadService};
use crate::torrents::{Manager, Snapshot, View};

pub(super) struct Service {
    pub shutdown: watch::Receiver<()>,
}

impl DownloadService for Service {
    async fn watch_downloads(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::WatchDownloadsRequest>,
    ) -> ServiceResult<ServiceStream<impl Encodable<api::WatchDownloadsResponse> + Send + use<>>>
    {
        let view =
            match request.media_id {
                Some(id) => View::Title(id.parse().map_err(|_| {
                    ConnectError::invalid_argument("Expected a Crabber media UUIDv7")
                })?),
                None => View::Downloads,
            };
        let manager = ctx
            .extensions()
            .get::<Manager>()
            .ok_or_else(|| ConnectError::unavailable("Downloads are not configured"))?;
        let viewer = manager.observe(view).await.map_err(|error| {
            tracing::error!(%error, "cannot schedule download progress");
            ConnectError::unavailable("Cannot refresh download progress")
        })?;

        let state = (viewer, self.shutdown.clone());
        Response::stream_ok(stream::unfold(
            state,
            |(mut viewer, mut shutdown)| async move {
                let snapshot = tokio::select! {
                    biased;
                    _ = shutdown.changed() => return None,
                    next = viewer.next_snapshot() => next?,
                };
                Some((Ok(response(snapshot)), (viewer, shutdown)))
            },
        ))
    }
}

fn response(snapshot: &Snapshot) -> api::WatchDownloadsResponse {
    let downloads = snapshot
        .downloads
        .iter()
        .map(|download| {
            let progress = download.progress.as_ref().map(|p| api::DownloadProgress {
                state: p.state.clone(),
                fraction: p.fraction,
                size_bytes: p.size,
                remaining_bytes: p.remaining,
                bytes_per_second: p.speed,
                eta_seconds: p.eta,
                needs_replacement: p.needs_replacement,
                next_retry_at: p.next_retry_at,
                ..Default::default()
            });

            api::Download {
                id: download.id.clone(),
                media_ids: download.titles.iter().map(ToString::to_string).collect(),
                progress: progress.into(),
                ..Default::default()
            }
        })
        .collect();

    api::WatchDownloadsResponse {
        downloads,
        unavailable: snapshot.unavailable,
        client_disk_full: snapshot.disk_full,
        ..Default::default()
    }
}
