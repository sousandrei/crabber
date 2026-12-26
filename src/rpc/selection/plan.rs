use super::{api, changed, storage};
use crate::{
    Database,
    acquisition::{Availability, Quality, Request},
    media::{Audience, Item, MediaId, MediaKind, Title, TitleId},
    rpc::discovery::{discovery, mode},
};
use connectrpc::{ConnectError, RequestContext, ServiceRequest};
use std::collections::{BTreeMap, BTreeSet};

pub(super) async fn units(
    ctx: &RequestContext,
    id: &str,
    adult: bool,
) -> Result<BTreeSet<MediaId>, ConnectError> {
    let service = discovery(ctx)?;
    let mode = mode(adult);
    let mut pending = vec![service.lookup(id, mode).await?];
    let mut units = BTreeSet::new();
    while let Some(item) = pending.pop() {
        match item {
            Item::Media(id, _) => {
                units.insert(id);
            }
            Item::Collection(id, _) => {
                let members = service.members(id, mode).await?;
                pending.extend(members.into_iter().map(|m| m.title.item));
            }
        }
    }
    Ok(units)
}

fn query(title: &Title, season: Option<u32>) -> znab::Query {
    let external = |system: &str| {
        title
            .external_ids
            .iter()
            .find(|id| id.system() == system)
            .map(crate::media::ExternalId::value)
    };
    znab::Query {
        title: title.metadata.title.clone(),
        year: title.metadata.year.and_then(|y| y.try_into().ok()),
        imdb: external("imdb").map(str::to_owned),
        tmdb: external("tmdb").and_then(|v| v.parse().ok()),
        tvdb: external("tvdb").and_then(|v| v.parse().ok()),
        category: match (title.audience, season) {
            (Audience::Adult, _) => 6000,
            (_, Some(_)) => 5000,
            _ => 2000,
        },
        season,
        episode: None,
    }
}

pub(super) async fn requests(
    db: &Database,
    units: BTreeSet<MediaId>,
    input: &ServiceRequest<'_, api::DownloadRequest>,
) -> Result<Vec<Request>, ConnectError> {
    use api::{Fallback as F, QualityPreset as Q};
    let quality = match input.quality.as_known() {
        Some(Q::Hd) => Quality::Hd,
        Some(Q::Unspecified | Q::FullHd) => Quality::FullHd,
        Some(Q::Uhd) => Quality::Uhd,
        Some(Q::Max) => Quality::Max,
        _ => return Err(ConnectError::invalid_argument("Unknown quality")),
    };
    let availability = match input.fallback.as_known() {
        Some(F::Strict) => Availability::Strict,
        Some(F::Unspecified | F::AcceptLower) => Availability::AcceptLower,
        Some(F::Upgrade) => Availability::Upgrade,
        _ => return Err(ConnectError::invalid_argument("Unknown fallback")),
    };
    let mut groups = BTreeMap::new();
    for id in units {
        if db.request_for(id).await.map_err(storage)?.is_some() {
            continue;
        }
        let title = db
            .title(TitleId::Media(id))
            .await
            .map_err(storage)?
            .ok_or_else(changed)?;
        let (source, season, episode) = if matches!(
            title.item,
            Item::Media(_, MediaKind::Episode | MediaKind::Special)
        ) {
            let (series, s, e) =
                db.episode_parent(id)
                    .await
                    .map_err(storage)?
                    .ok_or_else(|| {
                        ConnectError::failed_precondition("Missing or ambiguous episode numbering")
                    })?;
            let parent = db
                .title(TitleId::Collection(series))
                .await
                .map_err(storage)?
                .filter(|t| t.audience == title.audience)
                .ok_or_else(changed)?;
            (parent, Some(s), Some(e))
        } else {
            (title, None, None)
        };

        let group = groups
            .entry((source.item.id(), season))
            .or_insert_with(|| Request {
                query: query(&source, season),
                titles: vec![],
                quality,
                availability,
                language: input
                    .language
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .or(source.metadata.original_language),
                preferred: None,
            });
        group.titles.push((id, episode));
    }
    for request in groups.values_mut() {
        request.titles.sort_by_key(|t| t.1);
        if let [(_, number)] = request.titles.as_slice() {
            request.query.episode = *number;
        }
    }
    Ok(groups.into_values().collect())
}
