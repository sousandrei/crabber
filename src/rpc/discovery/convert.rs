use super::api;
use crate::{
    discovery::{Member, Page, Source},
    media::{Audience, CollectionKind, Item, MediaKind, Title},
    providers::ProviderResult,
};

fn kind(item: Item) -> api::TitleKind {
    use api::TitleKind;
    match item {
        Item::Media(_, MediaKind::Movie) => TitleKind::Movie,
        Item::Media(_, MediaKind::Episode) => TitleKind::Episode,
        Item::Media(_, MediaKind::Scene) => TitleKind::Scene,
        Item::Media(_, MediaKind::Special) => TitleKind::Special,
        Item::Collection(_, CollectionKind::Series) => TitleKind::Series,
        Item::Collection(_, CollectionKind::Season) => TitleKind::Season,
        Item::Collection(_, CollectionKind::Specials) => TitleKind::Specials,
        Item::Collection(_, CollectionKind::MovieFranchise) => TitleKind::MovieFranchise,
    }
}

fn source(value: Source) -> buffa::EnumValue<api::DiscoverySource> {
    use api::DiscoverySource;
    match value {
        Source::Tmdb => DiscoverySource::Tmdb,
        Source::Radarr => DiscoverySource::Radarr,
        Source::Skyhook => DiscoverySource::Skyhook,
        Source::AniList => DiscoverySource::AniList,
        Source::WhisparrMovies => DiscoverySource::WhisparrMovies,
        Source::WhisparrScenes => DiscoverySource::WhisparrScenes,
    }
    .into()
}

pub(super) fn status(page: &Page) -> api::DiscoveryStatus {
    api::DiscoveryStatus {
        refreshing: page.refreshing.iter().copied().map(source).collect(),
        unavailable: page.unavailable.iter().copied().map(source).collect(),
        ..Default::default()
    }
}

pub(super) fn page(page: Page) -> (Vec<api::Title>, api::DiscoveryStatus) {
    let state = status(&page);
    let titles = page.items.into_iter().map(title).collect();
    (titles, state)
}

pub(super) fn member(record: Member) -> api::TitleMember {
    api::TitleMember {
        position: record.position,
        title: title(ProviderResult::Stored(record.title)).into(),
        ..Default::default()
    }
}

fn title(result: ProviderResult<Title>) -> api::Title {
    let (entry, id) = match result {
        ProviderResult::Stored(entry) => {
            let id = entry.item.id().to_string();
            (entry, Some(id))
        }
        ProviderResult::Ambiguous(entry) => (*entry, None),
    };

    let data = entry.metadata;
    let display_title = data.display_title().to_owned();
    let dates = data.releases;
    let releases = api::ReleaseDates {
        theatrical: dates.theatrical.map(|d| d.to_string()),
        digital: dates.digital.map(|d| d.to_string()),
        physical: dates.physical.map(|d| d.to_string()),
        aired: dates.aired.map(|d| d.to_string()),
        released: dates.released.map(|d| d.to_string()),
        ..Default::default()
    };

    api::Title {
        has_poster: id.is_some() && data.poster.is_some(),
        has_background: id.is_some() && data.background.is_some(),
        id,
        kind: kind(entry.item).into(),
        display_title,
        original_language: data.original_language,
        year: data.year,
        runtime_seconds: data.runtime_seconds,
        rating: data.rating,
        anime: entry.anime,
        adult: entry.audience == Audience::Adult,
        synopsis: data.synopsis,
        releases: releases.into(),
        ..Default::default()
    }
}
