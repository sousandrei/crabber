mod plan;
use super::{
    access::{database, identity},
    messages::crabber::v1 as api,
    services::crabber::v1::SelectionService,
};
use crate::{
    acquisition::{Error, Manager},
    configuration::Retention,
    media::MediaId,
};
use connectrpc::{
    ConnectError, Encodable, RequestContext, Response, ServiceRequest, ServiceResult,
};
use std::sync::Arc;

pub(super) struct Service;

fn manager(ctx: &RequestContext) -> Result<&Manager, ConnectError> {
    identity(ctx)?;
    ctx.extensions()
        .get::<Arc<Manager>>()
        .map(Arc::as_ref)
        .ok_or_else(|| ConnectError::unavailable("Acquisition unavailable"))
}

fn changed() -> ConnectError {
    ConnectError::failed_precondition("Selection changed. Refresh and confirm the current titles")
}
fn storage<E>(_: E) -> ConnectError {
    ConnectError::internal("Could not access selection")
}

impl From<Retention> for api::RetentionPolicy {
    fn from(value: Retention) -> Self {
        match value {
            Retention::KeepEverything => Self::KeepEverything,
            Retention::Balanced => Self::Balanced,
            Retention::SaveSpace => Self::SaveSpace,
        }
    }
}

impl SelectionService for Service {
    async fn set_retention<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::SetRetentionRequest>,
    ) -> ServiceResult<impl Encodable<api::SetRetentionResponse> + Send + use<'a>> {
        if !identity(&ctx)?.login.administrator {
            return Err(ConnectError::permission_denied("Administrator required"));
        }
        let root = super::discovery::discovery(&ctx)?
            .lookup(request.id, super::discovery::mode(request.adult))
            .await?;
        if matches!(
            root,
            crate::media::Item::Collection(
                _,
                crate::media::CollectionKind::MovieFranchise
                    | crate::media::CollectionKind::Specials
            )
        ) {
            return Err(ConnectError::invalid_argument(
                "Choose a series, season or individual title",
            ));
        }
        let policy = match request.policy.as_known() {
            Some(api::RetentionPolicy::Unspecified) => None,
            Some(api::RetentionPolicy::KeepEverything) => Some(Retention::KeepEverything),
            Some(api::RetentionPolicy::Balanced) => Some(Retention::Balanced),
            Some(api::RetentionPolicy::SaveSpace) => Some(Retention::SaveSpace),
            None => return Err(ConnectError::invalid_argument("Unknown retention policy")),
        };
        database(&ctx)?
            .set_retention(&root.id().to_string(), policy)
            .await
            .map_err(storage)?;
        Response::ok(api::SetRetentionResponse::default())
    }

    async fn download<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::DownloadRequest>,
    ) -> ServiceResult<impl Encodable<api::DownloadResponse> + Send + use<'a>> {
        let user = &identity(&ctx)?.login.user_id;
        let service = manager(&ctx)?;
        let (root, units) = plan::units(&ctx, request.id, request.adult).await?;
        let preferences = plan::preferences(&request)?;
        let acquisition_ids = service
            .download(root, units, &preferences, user)
            .await
            .map_err(|e| match e {
                Error::Invalid => changed(),
                Error::Client => {
                    ConnectError::failed_precondition("Configure a download client and destination")
                }
                _ => storage(e),
            })?;
        Response::ok(api::DownloadResponse {
            acquisition_ids,
            ..Default::default()
        })
    }

    async fn get_selection<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::GetSelectionRequest>,
    ) -> ServiceResult<impl Encodable<api::GetSelectionResponse> + Send + use<'a>> {
        let service = manager(&ctx)?;
        let db = database(&ctx)?;
        let mut selected = Vec::new();
        let (root, units) = plan::units(&ctx, request.id, request.adult).await?;
        let future_requested_by = db
            .intent(&root.id().to_string())
            .await
            .map_err(storage)?
            .map(|i| i.requested_by);
        for id in units {
            let Some(row) = db.selection(id).await.map_err(storage)? else {
                continue;
            };
            let key = &row.acquisition_id;
            let job = db.current_transfer(key).await.map_err(storage)?;
            let shortage = service
                .status(key)
                .await
                .map_err(storage)?
                .and_then(|s| s.shortage);
            let (policy, expires_at) = db
                .retention_status(&id.to_string())
                .await
                .map_err(storage)?;
            selected.push(api::SelectedMedia {
                media_id: id.to_string(),
                effective_retention: api::RetentionPolicy::from(policy).into(),
                expires_at,
                requested_by: row.requested_by,
                download_id: job.map(|j| j.id),
                affected_media_ids: db.selection_scope(key).await.map_err(storage)?,
                required_bytes: shortage.map(|s| s.0),
                available_bytes: shortage.map(|s| s.1),
                acquisition_id: row.acquisition_id,
                ..Default::default()
            });
        }
        Response::ok(api::GetSelectionResponse {
            selected,
            future_requested_by,
            retention_override: db
                .retention_override(&root.id().to_string())
                .await
                .map_err(storage)?
                .map_or_default(api::RetentionPolicy::from)
                .into(),
            ..Default::default()
        })
    }

    async fn cancel<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::CancelRequest>,
    ) -> ServiceResult<impl Encodable<api::CancelResponse> + Send + use<'a>> {
        let service = manager(&ctx)?;
        let cancelled = match (request.collection_id, request.acquisition_id.is_empty()) {
            (Some(id), true) => database(&ctx)?.stop_additions(id).await.map_err(storage)?,
            (None, false) => service
                .cancel(request.acquisition_id)
                .await
                .map_err(storage)?,
            _ => {
                return Err(ConnectError::invalid_argument(
                    "Provide one acquisition or collection ID",
                ));
            }
        };
        if !cancelled {
            return Err(changed());
        }
        Response::ok(api::CancelResponse::default())
    }

    async fn review_cleanup<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::ReviewCleanupRequest>,
    ) -> ServiceResult<impl Encodable<api::ReviewCleanupResponse> + Send + use<'a>> {
        let service = manager(&ctx)?;
        super::discovery::discovery(&ctx)?
            .authorize_cleanup(super::discovery::mode(request.adult))?;
        let downloads = service
            .review_cleanup(request.adult)
            .await
            .map_err(storage)?
            .into_iter()
            .map(|job| api::CleanupDownload {
                download_id: job.id,
                media_ids: job.titles.iter().map(ToString::to_string).collect(),
                estimated_bytes: job.bytes,
                ..Default::default()
            })
            .collect();
        Response::ok(api::ReviewCleanupResponse {
            downloads,
            ..Default::default()
        })
    }

    async fn delete<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::DeleteRequest>,
    ) -> ServiceResult<impl Encodable<api::DeleteResponse> + Send + use<'a>> {
        let service = manager(&ctx)?;
        let db = database(&ctx)?;
        let ids = request
            .confirmed_media_ids
            .iter()
            .map(|id| {
                id.parse::<MediaId>()
                    .map_err(|_| ConnectError::invalid_argument("Invalid media ID"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let first = ids.first().ok_or_else(changed)?;
        let key = db
            .request_for(*first)
            .await
            .map_err(storage)?
            .ok_or_else(changed)?;
        let job = db
            .current_transfer(&key)
            .await
            .map_err(storage)?
            .filter(|job| job.id == request.download_id)
            .ok_or_else(changed)?;

        if request.early_cleanup {
            if !service
                .cleanup(&job.id, Some(&ids))
                .await
                .map_err(|_| changed())?
            {
                return Err(changed());
            }
        } else if job.hash.is_some() {
            service
                .torrents
                .as_ref()
                .ok_or_else(changed)?
                .remove(&job.id, &ids)
                .await
                .map_err(|e| match e {
                    crate::torrents::Error::Confirmation => changed(),
                    _ => storage(e),
                })?;
        } else {
            service
                .usenet
                .as_ref()
                .ok_or_else(changed)?
                .remove(&job.id, &ids)
                .await
                .map_err(|e| match e {
                    crate::usenet::Error::Confirmation => changed(),
                    _ => storage(e),
                })?;
        }
        Response::ok(api::DeleteResponse::default())
    }
}
