use super::{messages::crabber::v1 as api, services::crabber::v1::AccessService};
use crate::{Database, library::Identity};
use connectrpc::{
    ConnectError, Encodable, RequestContext, Response, ServiceRequest, ServiceResult,
};
use std::sync::Arc;

pub(super) struct Service;

pub(super) fn database(ctx: &RequestContext) -> Result<&Arc<Database>, ConnectError> {
    ctx.extensions()
        .get::<Arc<Database>>()
        .ok_or_else(|| ConnectError::unavailable("Jellyfin unavailable"))
}
pub(super) fn identity(ctx: &RequestContext) -> Result<&Identity, ConnectError> {
    ctx.extensions()
        .get::<Identity>()
        .ok_or_else(|| ConnectError::unauthenticated("Sign in first"))
}

impl AccessService for Service {
    async fn sign_in<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::SignInRequest>,
    ) -> ServiceResult<impl Encodable<api::SignInResponse> + Send + use<'a>> {
        let user = database(&ctx)?
            .sign_in(request.username, request.password)
            .await
            .map_err(|error| match error.downcast_ref::<jellyfin::Error>() {
                Some(jellyfin::Error::Credentials) => ConnectError::unauthenticated(
                    "Jellyfin sign-in failed or administrator access required",
                ),
                _ => ConnectError::unavailable("Check Jellyfin server and credentials"),
            })?;
        super::setup::preconfigured(&ctx, &user.login).await;
        Response::ok(api::SignInResponse {
            session: user.session,
            user_id: user.login.user_id.clone(),
            administrator: user.login.administrator,
            ..Default::default()
        })
    }

    async fn sign_out<'a>(
        &'a self,
        ctx: RequestContext,
        _: ServiceRequest<'_, api::SignOutRequest>,
    ) -> ServiceResult<impl Encodable<api::SignOutResponse> + Send + use<'a>> {
        database(&ctx)?.sign_out(&identity(&ctx)?.session).await;
        Response::ok(api::SignOutResponse::default())
    }

    async fn list_libraries<'a>(
        &'a self,
        ctx: RequestContext,
        _: ServiceRequest<'_, api::ListLibrariesRequest>,
    ) -> ServiceResult<impl Encodable<api::ListLibrariesResponse> + Send + use<'a>> {
        let login = &identity(&ctx)?.login;
        if !login.administrator {
            return Err(ConnectError::permission_denied("Administrator required"));
        }
        let libraries = login
            .client
            .libraries()
            .await
            .map_err(|_| ConnectError::unavailable("Library discovery failed"))?
            .into_iter()
            .map(|l| api::Library {
                name: l.name,
                locations: l.locations,
                ..Default::default()
            })
            .collect();
        Response::ok(api::ListLibrariesResponse {
            libraries,
            ..Default::default()
        })
    }
}
