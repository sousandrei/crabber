mod convert;
mod extras;
mod members;

use connectrpc::{
    ConnectError, Encodable, RequestContext, Response, ServiceRequest, ServiceResult,
};

use super::{messages::crabber::v1 as api, services::crabber::v1::DiscoveryService};
use crate::{
    discovery::{Discovery, Error, artwork::Kind},
    providers::Mode,
};

pub(super) struct Service;

pub(super) fn mode(adult: bool) -> Mode {
    if adult { Mode::Adult } else { Mode::General }
}

pub(super) fn discovery(ctx: &RequestContext) -> Result<&Discovery, ConnectError> {
    ctx.extensions()
        .get::<Discovery>()
        .ok_or_else(|| ConnectError::unavailable("Discovery is not running"))
}

impl From<Error> for ConnectError {
    fn from(error: Error) -> Self {
        match error {
            Error::InvalidId => ConnectError::invalid_argument("Expected a Crabber UUIDv7"),
            Error::AdultDisabled => ConnectError::permission_denied("Adult browsing is disabled"),
            Error::Unavailable => ConnectError::not_found("Title or artwork unavailable"),
            Error::Download(_) | Error::Provider(_) => {
                ConnectError::unavailable("Provider temporarily unavailable")
            }
            _ => ConnectError::internal("Could not read discovery data"),
        }
    }
}

impl DiscoveryService for Service {
    async fn search<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::SearchRequest>,
    ) -> ServiceResult<impl Encodable<api::SearchResponse> + Send + use<'a>> {
        let page = discovery(&ctx)?
            .search(request.query, mode(request.adult))
            .await?;
        let (titles, status) = convert::page(page);
        Response::ok(api::SearchResponse {
            titles,
            status: status.into(),
            ..Default::default()
        })
    }

    async fn get_homepage<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::GetHomepageRequest>,
    ) -> ServiceResult<impl Encodable<api::GetHomepageResponse> + Send + use<'a>> {
        use crate::discovery::Row;
        use tmdb::Feed;
        let pages = discovery(&ctx)?.homepage(mode(request.adult)).await?;
        let rows = pages
            .into_iter()
            .map(|(feed, page)| {
                let feed = match feed {
                    Row::TrendingAnime => api::HomepageFeed::TrendingAnime,
                    Row::UpcomingAnime => api::HomepageFeed::UpcomingAnime,
                    Row::General(Feed::TrendingMovies) => api::HomepageFeed::TrendingMovies,
                    Row::General(Feed::TrendingSeries) => api::HomepageFeed::TrendingSeries,
                    Row::General(Feed::UpcomingMovies) => api::HomepageFeed::UpcomingMovies,
                    Row::General(Feed::UpcomingSeries) => api::HomepageFeed::UpcomingSeries,
                };
                let (titles, status) = convert::page(page);
                api::HomepageRow {
                    feed: feed.into(),
                    titles,
                    status: status.into(),
                    ..Default::default()
                }
            })
            .collect();

        Response::ok(api::GetHomepageResponse {
            rows,
            ..Default::default()
        })
    }

    async fn get_trending_movies<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::GetTrendingMoviesRequest>,
    ) -> ServiceResult<impl Encodable<api::GetTrendingMoviesResponse> + Send + use<'a>> {
        let page = discovery(&ctx)?
            .trending_movies(mode(request.adult))
            .await
            .map_err(|error| {
                if matches!(error, Error::Unavailable) {
                    ConnectError::failed_precondition("No trending feed for this browsing mode")
                } else {
                    ConnectError::from(error)
                }
            })?;
        let (titles, status) = convert::page(page);
        Response::ok(api::GetTrendingMoviesResponse {
            titles,
            status: status.into(),
            ..Default::default()
        })
    }

    async fn get_title_extras<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::GetTitleExtrasRequest>,
    ) -> ServiceResult<impl Encodable<api::GetTitleExtrasResponse> + Send + use<'a>> {
        let data = discovery(&ctx)?
            .extras(request.id, mode(request.adult))
            .await?;
        Response::ok(extras::convert(data))
    }

    async fn get_title<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::GetTitleRequest>,
    ) -> ServiceResult<impl Encodable<api::GetTitleResponse> + Send + use<'a>> {
        let service = discovery(&ctx)?;
        let mode = mode(request.adult);
        let item = service.lookup(request.id, mode).await?;
        let page = service.details(item.id(), mode).await?;
        let (mut titles, status) = convert::page(page);
        let title = titles
            .pop()
            .ok_or_else(|| ConnectError::not_found("Title unavailable"))?;

        let mut availability = None;
        if let Some(db) = ctx.extensions().get::<std::sync::Arc<crate::Database>>()
            && let Some(library) = db.library.get()
        {
            let path = if let Some(manager) = ctx
                .extensions()
                .get::<std::sync::Arc<crate::acquisition::Manager>>()
            {
                manager
                    .playback_path(item.id())
                    .await
                    .map_err(|_| ConnectError::internal("Could not read the download manifest"))?
            } else {
                None
            };
            availability = library.lookup(db, item.id(), path.as_deref()).await.ok();
        }

        Response::ok(api::GetTitleResponse {
            library_checked: availability.is_some(),
            watch_url: availability.flatten(),
            title: title.into(),
            status: status.into(),
            ..Default::default()
        })
    }

    async fn list_seasons<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::ListSeasonsRequest>,
    ) -> ServiceResult<impl Encodable<api::ListSeasonsResponse> + Send + use<'a>> {
        let (seasons, status) = members::list(
            discovery(&ctx)?,
            request.series_id,
            mode(request.adult),
            members::List::Seasons,
        )
        .await?;
        Response::ok(api::ListSeasonsResponse {
            seasons,
            status: status.into(),
            ..Default::default()
        })
    }

    async fn list_episodes<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::ListEpisodesRequest>,
    ) -> ServiceResult<impl Encodable<api::ListEpisodesResponse> + Send + use<'a>> {
        let (episodes, status) = members::list(
            discovery(&ctx)?,
            request.parent_id,
            mode(request.adult),
            members::List::Episodes,
        )
        .await?;
        Response::ok(api::ListEpisodesResponse {
            episodes,
            status: status.into(),
            ..Default::default()
        })
    }

    async fn get_artwork<'a>(
        &'a self,
        ctx: RequestContext,
        request: ServiceRequest<'_, api::GetArtworkRequest>,
    ) -> ServiceResult<impl Encodable<api::GetArtworkResponse> + Send + use<'a>> {
        let kind = match request.kind.as_known() {
            Some(api::ArtworkKind::Poster) => Kind::Poster,
            Some(api::ArtworkKind::Background) => Kind::Background,
            _ => {
                return Err(ConnectError::invalid_argument(
                    "Choose poster or background artwork",
                ));
            }
        };

        let service = discovery(&ctx)?;
        let mode = mode(request.adult);
        let item = service.lookup(request.id, mode).await?;
        let image = service
            .artwork
            .get(item.id(), kind, mode)
            .await?
            .ok_or_else(|| ConnectError::not_found("Artwork unavailable"))?;

        Response::ok(api::GetArtworkResponse {
            content_type: image.content_type.into(),
            data: image.bytes,
            ..Default::default()
        })
    }
}
