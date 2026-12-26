use super::api;
use crate::{
    acquisition::{Availability, Preferences, Quality},
    media::{Item, MediaId},
    rpc::discovery::{discovery, mode},
};
use connectrpc::{ConnectError, RequestContext, ServiceRequest};
use std::collections::BTreeSet;

pub(super) async fn units(
    ctx: &RequestContext,
    id: &str,
    adult: bool,
) -> Result<(Item, BTreeSet<MediaId>), ConnectError> {
    let service = discovery(ctx)?;
    let mode = mode(adult);
    let root = service.lookup(id, mode).await?;
    let mut pending = vec![root];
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
    Ok((root, units))
}

pub(super) fn preferences(
    input: &ServiceRequest<'_, api::DownloadRequest>,
) -> Result<Preferences, ConnectError> {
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

    Ok(Preferences {
        quality,
        availability,
        language: input
            .language
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned),
    })
}
