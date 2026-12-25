use connectrpc::ConnectError;

use super::{Discovery, Mode, api, convert};
use crate::media::{CollectionKind, Item, MediaKind};

pub(super) enum List {
    Seasons,
    Episodes,
}

pub(super) async fn list(
    service: &Discovery,
    id: &str,
    mode: Mode,
    list: List,
) -> Result<(Vec<api::TitleMember>, api::DiscoveryStatus), ConnectError> {
    let item = service.lookup(id, mode).await?;
    let Item::Collection(parent, kind) = item else {
        return Err(ConnectError::invalid_argument("Expected a collection ID"));
    };

    let status = match (&list, kind) {
        (_, CollectionKind::Series) => {
            let page = service.details(item.id(), mode).await?;
            convert::status(&page)
        }
        (List::Episodes, CollectionKind::Season | CollectionKind::Specials) => {
            api::DiscoveryStatus::default()
        }
        _ => {
            return Err(ConnectError::invalid_argument(
                "Unsupported collection type",
            ));
        }
    };

    let members = service.members(parent, mode).await?;
    let selected = members
        .into_iter()
        .filter(|member| match list {
            List::Seasons => matches!(
                member.title.item,
                Item::Collection(_, CollectionKind::Season | CollectionKind::Specials)
            ),
            List::Episodes => matches!(
                member.title.item,
                Item::Media(_, MediaKind::Episode | MediaKind::Special)
            ),
        })
        .map(convert::member)
        .collect();
    Ok((selected, status))
}
