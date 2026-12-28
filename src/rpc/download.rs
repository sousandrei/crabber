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
    async fn retry_stalled<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::RetryStalledRequest>,
    ) -> ServiceResult<impl Encodable<api::RetryStalledResponse> + Send + use<'a>> {
        super::access::identity(&ctx)?;
        let manager = ctx
            .extensions()
            .get::<Manager>()
            .ok_or_else(|| ConnectError::unavailable("Torrent client unavailable"))?;
        if !manager
            .retry_stalled(request.download_id)
            .await
            .map_err(|e| unavailable(&e))?
        {
            return Err(ConnectError::failed_precondition(
                "Download changed or recovery is already in progress",
            ));
        }
        Response::ok(api::RetryStalledResponse::default())
    }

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
        let torrents = ctx.extensions().get::<Manager>();
        let usenet = ctx.extensions().get::<crate::usenet::Manager>();
        if torrents.is_none() && usenet.is_none() {
            return Err(ConnectError::unavailable("Downloads are not configured"));
        }
        let mut viewers = Viewers {
            torrents: match torrents {
                Some(m) => Some(m.observe(view).await.map_err(|e| unavailable(&e))?),
                None => None,
            },
            usenet: match usenet {
                Some(m) => Some(m.observe(view).await.map_err(|e| unavailable(&e))?),
                None => None,
            },
            torrent_state: None,
            nzb_state: None,
            shutdown: self.shutdown.clone(),
        };
        if let Some(viewer) = &mut viewers.torrents {
            viewers.torrent_state = viewer.next_snapshot().await.cloned();
        }
        if let Some(viewer) = &mut viewers.usenet {
            viewers.nzb_state = viewer.next().await;
        }

        Response::stream_ok(stream::unfold(
            (viewers, true),
            |(mut viewers, initial)| async move {
                if !initial {
                    viewers.changed().await?;
                }
                let mut message = api::WatchDownloadsResponse::default();
                for state in viewers.torrent_state.iter().chain(viewers.nzb_state.iter()) {
                    let client = response(state);
                    message.downloads.extend(client.downloads);
                    message.unavailable |= client.unavailable;
                    message.client_disk_full |= client.client_disk_full;
                }
                Some((Ok(message), (viewers, false)))
            },
        ))
    }
}

fn unavailable(error: &impl std::fmt::Display) -> ConnectError {
    tracing::error!(%error,"cannot schedule download progress");
    ConnectError::unavailable("Cannot refresh download progress")
}

struct Viewers {
    torrents: Option<crate::torrents::Viewer>,
    usenet: Option<crate::usenet::Viewer>,
    torrent_state: Option<Snapshot>,
    nzb_state: Option<Snapshot>,
    shutdown: watch::Receiver<()>,
}

impl Viewers {
    async fn changed(&mut self) -> Option<()> {
        loop {
            tokio::select! {
                biased;
                _=self.shutdown.changed()=>return None,
                snapshot=async{self.torrents.as_mut()?.next_snapshot().await.cloned()},if self.torrents.is_some()=>{
                    self.torrent_state=Some(snapshot?);
                    return Some(());
                }
                snapshot=async{self.usenet.as_mut()?.next().await},if self.usenet.is_some()=>{
                    if self.nzb_state!=snapshot{
                        self.nzb_state=Some(snapshot?);
                        return Some(());
                    }
                }
            }
        }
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
                availability: p.availability,
                seeds: p.seeds,
                peers: p.peers,
                replacement_at: p.replacement_at,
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
