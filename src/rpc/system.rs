mod resources;
use super::messages::crabber::v1 as api;
use super::services::crabber::v1::SystemService;
use connectrpc::{Encodable, RequestContext, Response, ServiceRequest, ServiceResult};

pub(super) struct System;

impl SystemService for System {
    async fn get_resources<'a>(
        &'a self,
        ctx: RequestContext,
        _request: ServiceRequest<'_, api::GetResourcesRequest>,
    ) -> ServiceResult<impl Encodable<api::GetResourcesResponse> + Send + use<'a>> {
        super::access::identity(&ctx)?;
        let db = super::access::database(&ctx)?;
        Response::ok(resources::read(db).await)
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
        _: ServiceRequest<'_, api::GetSystemInfoRequest>,
    ) -> impl Future<
        Output = ServiceResult<impl Encodable<api::GetSystemInfoResponse> + Send + use<'a>>,
    > + Send {
        std::future::ready(Response::ok(api::GetSystemInfoResponse {
            info: api::SystemInfo {
                version: env!("CARGO_PKG_VERSION").into(),
                ..Default::default()
            }
            .into(),
            ..Default::default()
        }))
    }
}
