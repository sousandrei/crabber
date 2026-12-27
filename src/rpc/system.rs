mod resources;
use super::messages::crabber::v1 as api;
pub(super) use resources::Sampler;
use std::{future::ready, time::Duration};

use connectrpc::{
    ConnectError, Encodable, RequestContext, Response, ServiceRequest, ServiceResult, ServiceStream,
};
use futures_util::stream;
use tokio::{
    sync::watch,
    time::{Instant, MissedTickBehavior, interval},
};

use super::{
    messages::crabber::v1::{
        GetSystemInfoRequest, GetSystemInfoResponse, SystemInfo, WatchSystemInfoRequest,
        WatchSystemInfoResponse,
    },
    services::crabber::v1::SystemService,
};

pub(super) struct System {
    pub samples: Sampler,
    pub started: Instant,
    pub shutdown: watch::Receiver<()>,
}

fn info(started: Instant) -> SystemInfo {
    SystemInfo {
        version: env!("CARGO_PKG_VERSION").into(),
        uptime_seconds: started.elapsed().as_secs(),
        ..Default::default()
    }
}

impl SystemService for System {
    async fn get_resources<'a>(
        &'a self,
        ctx: RequestContext,
        _request: ServiceRequest<'_, api::GetResourcesRequest>,
    ) -> ServiceResult<impl Encodable<api::GetResourcesResponse> + Send + use<'a>> {
        super::access::identity(&ctx)?;
        let db = super::access::database(&ctx)?;
        Response::ok(self.samples.read(db, info(self.started)).await)
    }

    async fn get_media_sizes<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::GetMediaSizesRequest>,
    ) -> ServiceResult<impl Encodable<api::GetMediaSizesResponse> + Send + use<'a>> {
        super::access::identity(&ctx)?;
        let db = super::access::database(&ctx)?;
        let ids = &request.media_ids;
        Response::ok(resources::sizes(db, ids).await?)
    }

    fn get_system_info<'a>(
        &'a self,
        _: RequestContext,
        _: ServiceRequest<'_, GetSystemInfoRequest>,
    ) -> impl Future<Output = ServiceResult<impl Encodable<GetSystemInfoResponse> + Send + use<'a>>> + Send
    {
        ready(Response::ok(GetSystemInfoResponse {
            info: info(self.started).into(),
            ..Default::default()
        }))
    }

    fn watch_system_info(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, WatchSystemInfoRequest>,
    ) -> impl Future<
        Output = ServiceResult<
            ServiceStream<impl Encodable<WatchSystemInfoResponse> + Send + use<>>,
        >,
    > + Send {
        ready(self.watch(request.interval_seconds.unwrap_or(5)))
    }
}

impl System {
    fn watch(&self, seconds: u32) -> ServiceResult<ServiceStream<WatchSystemInfoResponse>> {
        if !(1..=60).contains(&seconds) {
            return Err(ConnectError::invalid_argument(
                "interval_seconds must be between 1 and 60",
            ));
        }

        let started = self.started;
        let mut ticks = interval(Duration::from_secs(u64::from(seconds)));
        ticks.set_missed_tick_behavior(MissedTickBehavior::Skip);

        // Drive ticks from the response body. Dropping the stream also drops its timer.
        let state = (ticks, self.shutdown.clone());
        Response::stream_ok(stream::unfold(
            state,
            move |(mut ticks, mut shutdown)| async move {
                tokio::select! {
                    biased;
                    _ = shutdown.changed() => return None,
                    _ = ticks.tick() => {}
                }
                let update = WatchSystemInfoResponse {
                    info: info(started).into(),
                    ..Default::default()
                };
                Some((Ok(update), (ticks, shutdown)))
            },
        ))
    }
}
