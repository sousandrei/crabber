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

pub(super) fn administrator(ctx: &RequestContext) -> Result<&jellyfin::Login, ConnectError> {
    let user = identity(ctx)?;
    if !user.administrator {
        return Err(ConnectError::permission_denied("Administrator required"));
    }
    user.login
        .as_deref()
        .ok_or_else(|| ConnectError::failed_precondition("This operation requires Jellyfin"))
}

impl AccessService for Service {
    fn get_session<'a>(
        &'a self,
        ctx: RequestContext,
        _: ServiceRequest<'_, api::GetSessionRequest>,
    ) -> impl Future<
        Output = ServiceResult<impl Encodable<api::GetSessionResponse> + Send + use<'a>>,
    > + Send {
        std::future::ready(identity(&ctx).and_then(|user| {
            Response::ok(api::GetSessionResponse {
                username: user.username.clone(),
                user_id: user.user_id.clone(),
                administrator: user.administrator,
                ..Default::default()
            })
        }))
    }

    async fn sign_in<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::SignInRequest>,
    ) -> ServiceResult<impl Encodable<api::SignInResponse> + Send + use<'a>> {
        let db = database(&ctx)?;
        #[cfg(feature = "dev-auth")]
        let sign_in = db.development_login(request.username, request.password);
        #[cfg(not(feature = "dev-auth"))]
        let sign_in = db.sign_in(request.username, request.password);
        let user =
            sign_in
                .await
                .map_err(|error| match error.downcast_ref::<jellyfin::Error>() {
                    Some(jellyfin::Error::Credentials) => ConnectError::unauthenticated(
                        "Jellyfin sign-in failed or administrator access required",
                    ),
                    _ => ConnectError::unavailable("Check Jellyfin server and credentials"),
                })?;
        if let Some(login) = &user.login {
            super::setup::preconfigured(&ctx, login).await;
        }
        Ok(crate::library::cookie::reply(
            &ctx,
            user.session,
            |session| api::SignInResponse {
                session,
                user_id: user.user_id,
                administrator: user.administrator,
                ..Default::default()
            },
        ))
    }

    async fn sign_out<'a>(
        &'a self,
        ctx: RequestContext,
        _: ServiceRequest<'_, api::SignOutRequest>,
    ) -> ServiceResult<impl Encodable<api::SignOutResponse> + Send + use<'a>> {
        database(&ctx)?
            .sign_out(identity(&ctx)?)
            .await
            .map_err(|_| ConnectError::unavailable("Could not revoke session"))?;
        Ok(crate::library::cookie::reply(&ctx, String::new(), |_| {
            api::SignOutResponse::default()
        }))
    }

    async fn list_libraries<'a>(
        &'a self,
        ctx: RequestContext,
        _: ServiceRequest<'_, api::ListLibrariesRequest>,
    ) -> ServiceResult<impl Encodable<api::ListLibrariesResponse> + Send + use<'a>> {
        let login = administrator(&ctx)?;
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
