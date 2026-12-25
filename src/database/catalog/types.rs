use super::{CatalogError, Result};
use crate::media::{Audience, CollectionKind, Item, MediaKind};

pub(super) fn kind(item: Item) -> &'static str {
    match item {
        Item::Media(_, MediaKind::Movie) => "movie",
        Item::Media(_, MediaKind::Episode) => "episode",
        Item::Media(_, MediaKind::Special) => "special",
        Item::Media(_, MediaKind::Scene) => "scene",
        Item::Collection(_, CollectionKind::Season) => "season",
        Item::Collection(_, CollectionKind::Series) => "series",
        Item::Collection(_, CollectionKind::MovieFranchise) => "movie_franchise",
        Item::Collection(_, CollectionKind::Specials) => "specials",
    }
}

pub(super) fn item(id: &str, kind: &str) -> Result<Item> {
    Ok(match kind {
        "movie" => Item::Media(id.parse()?, MediaKind::Movie),
        "episode" => Item::Media(id.parse()?, MediaKind::Episode),
        "special" => Item::Media(id.parse()?, MediaKind::Special),
        "scene" => Item::Media(id.parse()?, MediaKind::Scene),
        "season" => Item::Collection(id.parse()?, CollectionKind::Season),
        "series" => Item::Collection(id.parse()?, CollectionKind::Series),
        "movie_franchise" => Item::Collection(id.parse()?, CollectionKind::MovieFranchise),
        "specials" => Item::Collection(id.parse()?, CollectionKind::Specials),
        _ => return Err(CatalogError::InvalidTitle),
    })
}

pub(super) fn audience(audience: Audience) -> &'static str {
    match audience {
        Audience::General => "general",
        Audience::Adult => "adult",
        Audience::Unknown => "unknown",
    }
}

pub(super) fn parse_audience(value: &str) -> Result<Audience> {
    match value {
        "general" => Ok(Audience::General),
        "adult" => Ok(Audience::Adult),
        "unknown" => Ok(Audience::Unknown),
        _ => Err(CatalogError::InvalidTitle),
    }
}
