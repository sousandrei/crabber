mod history;
mod plan;
use super::{
    access::{database, identity},
    messages::crabber::v1 as api,
    services::crabber::v1::SelectionService,
};
use crate::{
    acquisition::{Availability, Error, Manager},
    configuration::Retention,
    media::{CollectionKind, Item, MediaId},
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

fn release_error(error: Error) -> ConnectError {
    match error {
        Error::Invalid | Error::Pending => {
            ConnectError::failed_precondition("Download or release changed. Refresh and try again")
        }
        _ => storage(error),
    }
}

impl SelectionService for Service {
    async fn list_releases<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::ListReleasesRequest>,
    ) -> ServiceResult<impl Encodable<api::ListReleasesResponse> + Send + use<'a>> {
        let (options, incomplete) = manager(&ctx)?
            .list_releases(request.acquisition_id, request.download_id)
            .await
            .map_err(release_error)?;
        let releases = options
            .into_iter()
            .map(|item| {
                use crate::acquisition::Quality;
                let source = item.candidate;
                api::ReleaseOption {
                    id: item.key,
                    title: source.title().to_owned(),
                    indexer: source.source().to_owned(),
                    protocol: format!("{:?}", source.protocol()),
                    size_bytes: source.size(),
                    seeders: source.details().seeders,
                    current: item.current,
                    outside_preset: item.outside_preset,
                    quality: match item.quality {
                        Quality::Hd => "720p",
                        Quality::FullHd => "1080p",
                        Quality::Uhd => "4K",
                        Quality::Max => "Max",
                    }
                    .to_owned(),
                    ..Default::default()
                }
            })
            .collect();
        Response::ok(api::ListReleasesResponse {
            releases,
            incomplete,
            ..Default::default()
        })
    }

    async fn choose_release<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::ChooseReleaseRequest>,
    ) -> ServiceResult<impl Encodable<api::ChooseReleaseResponse> + Send + use<'a>> {
        manager(&ctx)?
            .choose_release(
                request.acquisition_id,
                request.download_id,
                request.release_id,
            )
            .await
            .map_err(release_error)?;
        tracing::info!("manual alternative queued");
        Response::ok(api::ChooseReleaseResponse::default())
    }

    async fn get_request_defaults<'a>(
        &'a self,
        ctx: RequestContext,
        _: ServiceRequest<'_, api::GetRequestDefaultsRequest>,
    ) -> ServiceResult<impl Encodable<api::GetRequestDefaultsResponse> + Send + use<'a>> {
        let user = &identity(&ctx)?.user_id;
        let saved = database(&ctx)?
            .request_defaults(user)
            .await
            .map_err(storage)?
            .map(|json| serde_json::from_str::<crate::acquisition::Preferences>(&json))
            .transpose()
            .map_err(storage)?;
        let fallback = match saved.as_ref().map_or_default(|p| p.availability) {
            Availability::Strict => api::Fallback::Strict,
            Availability::AcceptLower => api::Fallback::AcceptLower,
            Availability::Upgrade => api::Fallback::Upgrade,
        };
        Response::ok(api::GetRequestDefaultsResponse {
            language: saved.and_then(|p| p.language),
            fallback: fallback.into(),
            ..Default::default()
        })
    }

    async fn retry_search<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::RetrySearchRequest>,
    ) -> ServiceResult<impl Encodable<api::RetrySearchResponse> + Send + use<'a>> {
        let service = manager(&ctx)?;
        let media = request
            .media_id
            .parse::<MediaId>()
            .map_err(|_| ConnectError::invalid_argument("Invalid media ID"))?;
        if !service
            .retry_search_now(media, request.acquisition_id)
            .await
            .map_err(storage)?
        {
            return Err(ConnectError::failed_precondition(
                "This search is no longer waiting",
            ));
        }
        tracing::info!("immediate search requested");
        Response::ok(api::RetrySearchResponse::default())
    }

    async fn retry_library_update<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::RetryLibraryUpdateRequest>,
    ) -> ServiceResult<impl Encodable<api::RetryLibraryUpdateResponse> + Send + use<'a>> {
        identity(&ctx)?;
        let db = database(&ctx)?;
        let id = request
            .media_id
            .parse::<MediaId>()
            .map_err(|_| ConnectError::invalid_argument("Invalid media ID"))?;
        if !db.retry_library_update(id).await.map_err(storage)? {
            return Err(changed());
        }
        tracing::info!("library refresh requested");
        Response::ok(api::RetryLibraryUpdateResponse::default())
    }

    async fn list_activity<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::ListActivityRequest>,
    ) -> ServiceResult<impl Encodable<api::ListActivityResponse> + Send + use<'a>> {
        identity(&ctx)?;
        super::discovery::discovery(&ctx)?.authorize_mode(super::discovery::mode(request.adult))?;
        let audience = if request.adult { "adult" } else { "general" };
        let rows = database(&ctx)?.activity(audience).await.map_err(storage)?;

        let mut replacements = Vec::new();
        for row in &rows {
            if let Some(json) = &row.history {
                replacements
                    .push(history::replacements(&row.acquisition_id, json).map_err(storage)?);
            }
        }

        let units = rows
            .into_iter()
            .map(|row| {
                let title = api::Title {
                    kind: match row.kind.as_str() {
                        "series" => api::TitleKind::Series,
                        "movie" => api::TitleKind::Movie,
                        "scene" => api::TitleKind::Scene,
                        "special" => api::TitleKind::Special,
                        _ => api::TitleKind::Episode,
                    }
                    .into(),
                    id: Some(row.id),
                    adult: request.adult,
                    anime: row.anime,
                    display_title: row.title,
                    has_poster: row.poster.is_some(),
                    has_background: row.background.is_some(),
                    ..Default::default()
                };
                api::ActivityUnit {
                    media_id: row.media_id,
                    acquisition_id: row.acquisition_id,
                    title: title.into(),
                    season: row.season.and_then(|n| n.try_into().ok()),
                    episode: row.episode.and_then(|n| n.try_into().ok()),
                    release_date: row.release,
                    next_attempt: row.next_attempt,
                    required_bytes: row.required.and_then(|n| n.try_into().ok()),
                    free_bytes: row.free.and_then(|n| n.try_into().ok()),
                    in_jellyfin: row.jellyfin_item.is_some(),
                    jellyfin_delayed: row.jellyfin_delayed,
                    incomplete_search: row.incomplete.unwrap_or_default(),
                    match_unavailable: row.unavailable_matches > 0,
                    submitted: row.submitted,
                    completed_at: row.completed_at,
                    completed_download_id: row.completed_download_id,
                    completed_client: row.completed_client,
                    ..Default::default()
                }
            })
            .collect();

        Response::ok(api::ListActivityResponse {
            units,
            replacements,
            ..Default::default()
        })
    }

    async fn list_library<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::ListLibraryRequest>,
    ) -> ServiceResult<impl Encodable<api::ListLibraryResponse> + Send + use<'a>> {
        use api::TitleKind;
        identity(&ctx)?;
        super::discovery::discovery(&ctx)?.authorize_mode(super::discovery::mode(request.adult))?;
        let audience = if request.adult { "adult" } else { "general" };
        let filter = match request.kind.as_known() {
            Some(TitleKind::Unspecified) => "",
            Some(TitleKind::Movie) => "movie",
            Some(TitleKind::Scene) if request.adult => "scene",
            Some(TitleKind::Series) => "series",
            _ => return Err(ConnectError::invalid_argument("Unsupported library filter")),
        };

        let mut rows = database(&ctx)?
            .library_page(request.after_id, filter, audience)
            .await
            .map_err(storage)?;
        let more = rows.len() > 48;
        rows.truncate(48);
        let next_after_id = rows.last().filter(|_| more).map(|row| row.id.clone());

        let mut entries = Vec::with_capacity(rows.len());
        for row in rows {
            let kind = match row.kind.as_str() {
                "movie" => TitleKind::Movie,
                "scene" => TitleKind::Scene,
                "series" => TitleKind::Series,
                "episode" => TitleKind::Episode,
                "special" => TitleKind::Special,
                _ => TitleKind::Unspecified,
            };
            let title = api::Title {
                id: Some(row.id),
                adult: request.adult,
                anime: row.anime,
                kind: kind.into(),
                display_title: row.name,
                year: row.year.and_then(|y| y.try_into().ok()),
                rating: row.rating,
                has_poster: row.poster.is_some(),
                has_background: row.background,
                ..Default::default()
            };
            entries.push(api::LibraryEntry {
                title: title.into(),
                media_ids: serde_json::from_str(&row.units).map_err(storage)?,
                in_jellyfin: row.available.try_into().map_err(storage)?,
                following: row.following,
                ..Default::default()
            });
        }
        Response::ok(api::ListLibraryResponse {
            entries,
            next_after_id,
            ..Default::default()
        })
    }

    async fn list_selections<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::ListSelectionsRequest>,
    ) -> ServiceResult<impl Encodable<api::ListSelectionsResponse> + Send + use<'a>> {
        identity(&ctx)?;
        super::discovery::discovery(&ctx)?.authorize_mode(super::discovery::mode(request.adult))?;
        let limit = match request.limit {
            0 => 50,
            1..=200 => request.limit,
            _ => return Err(ConnectError::invalid_argument("Limit must be at most 200")),
        };
        let audience = if request.adult { "adult" } else { "general" };
        let mut rows = database(&ctx)?
            .selection_page(audience, request.after_id, i64::from(limit) + 1)
            .await
            .map_err(storage)?;
        let more = rows.len() > limit as usize;
        if more {
            rows.pop();
        }
        let next_after_id = rows.last().filter(|_| more).map(|row| row.id.clone());
        let selections = rows
            .into_iter()
            .map(|r| api::SelectionSummary {
                id: r.id,
                title: r.title,
                kind: r.kind,
                requested_by: r.requested_by,
                acquisition_id: r.acquisition_id,
                download_id: r.download_id,
                ..Default::default()
            })
            .collect();
        Response::ok(api::ListSelectionsResponse {
            selections,
            next_after_id,
            ..Default::default()
        })
    }

    async fn set_retention<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::SetRetentionRequest>,
    ) -> ServiceResult<impl Encodable<api::SetRetentionResponse> + Send + use<'a>> {
        if !identity(&ctx)?.administrator {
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
        tracing::info!("retention updated");
        Response::ok(api::SetRetentionResponse::default())
    }

    async fn download<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::DownloadRequest>,
    ) -> ServiceResult<impl Encodable<api::DownloadResponse> + Send + use<'a>> {
        let user = &identity(&ctx)?.user_id;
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
        tracing::info!(acquisitions = acquisition_ids.len(), "selection saved");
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
            let (download_id, affected_media_ids) =
                match db.download_scope(id).await.map_err(storage)? {
                    Some(job) => (Some(job.id), job.titles),
                    None => (None, db.selection_scope(key).await.map_err(storage)?),
                };
            let progress = service.status(key).await.map_err(storage)?;
            let shortage = progress.as_ref().and_then(|s| s.shortage);
            let (policy, expires_at) = db
                .retention_status(&id.to_string())
                .await
                .map_err(storage)?;
            selected.push(api::SelectedMedia {
                media_id: id.to_string(),
                effective_retention: api::RetentionPolicy::from(policy).into(),
                expires_at,
                requested_by: row.requested_by,
                download_id,
                affected_media_ids,
                match_unavailable: progress.as_ref().is_some_and(|s| s.unavailable_matches > 0),
                incomplete_search: progress.is_some_and(|s| s.incomplete_search),
                required_bytes: shortage.map(|s| s.0),
                available_bytes: shortage.map(|s| s.1),
                acquisition_id: row.acquisition_id,
                ..Default::default()
            });
        }
        Response::ok(api::GetSelectionResponse {
            selected,
            future_requested_by,
            future_season_ids: match root {
                Item::Collection(series, CollectionKind::Series) => {
                    db.followed_seasons(series).await.map_err(storage)?
                }
                _ => Vec::new(),
            },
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
        tracing::info!("selection cancelled");
        Response::ok(api::CancelResponse::default())
    }

    async fn review_cleanup<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::ReviewCleanupRequest>,
    ) -> ServiceResult<impl Encodable<api::ReviewCleanupResponse> + Send + use<'a>> {
        let service = manager(&ctx)?;
        super::discovery::discovery(&ctx)?.authorize_mode(super::discovery::mode(request.adult))?;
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

    async fn narrow_selection<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::NarrowSelectionRequest>,
    ) -> ServiceResult<impl Encodable<api::NarrowSelectionResponse> + Send + use<'a>> {
        let service = manager(&ctx)?;
        let parse = |value: &str| {
            value
                .parse::<MediaId>()
                .map_err(|_| ConnectError::invalid_argument("Invalid episode ID"))
        };
        let confirmed = request
            .confirmed_media_ids
            .iter()
            .map(|id| parse(id))
            .collect::<Result<Vec<_>, _>>()?;
        let retained = request
            .retained_media_ids
            .iter()
            .map(|id| parse(id))
            .collect::<Result<Vec<_>, _>>()?;
        if !service
            .narrow(
                request.acquisition_id,
                request.download_id,
                &confirmed,
                &retained,
            )
            .await
            .map_err(storage)?
        {
            return Err(changed());
        }
        tracing::info!("selection narrowed");
        Response::ok(api::NarrowSelectionResponse::default())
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
        db.request_for(*first)
            .await
            .map_err(storage)?
            .ok_or_else(changed)?;
        let job = db
            .download_scope(*first)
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
        } else if job.torrent {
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
        tracing::info!("removal queued");
        Response::ok(api::DeleteResponse::default())
    }
}
