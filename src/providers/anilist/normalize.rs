use anilist::{Anime, Format, StartDate, Titles};
use time::Date;

use super::Mode;
use crate::{
    media::{
        Audience, CollectionId, CollectionKind, ExternalId, InvalidId, Item, MediaId, MediaKind,
        Metadata, Title,
    },
    providers::nonempty,
};

fn item(format: Format, episodes: Option<u32>) -> Option<Item> {
    // An episode count can describe the format but supplies no episode identities.
    match format {
        Format::Movie => Some(Item::Media(MediaId::generate(), MediaKind::Movie)),
        Format::Ova | Format::Ona | Format::Special if episodes == Some(1) => {
            Some(Item::Media(MediaId::generate(), MediaKind::Special))
        }
        Format::Tv | Format::TvShort | Format::Ova | Format::Ona | Format::Special => Some(
            Item::Collection(CollectionId::generate(), CollectionKind::Series),
        ),
        Format::Music | Format::Unknown => None,
    }
}

fn names(titles: Titles) -> Option<(String, Option<String>)> {
    let original = nonempty(titles.native);
    let fallback = nonempty(titles.romaji)
        .or_else(|| nonempty(titles.english))
        .or_else(|| original.clone())?;
    Some((fallback, original))
}

fn full_date(start: &StartDate) -> Option<Date> {
    Date::from_calendar_date(start.year?, start.month?.try_into().ok()?, start.day?).ok()
}

fn image(url: Option<String>) -> Option<String> {
    url.filter(|url| url.starts_with("https://"))
}

pub(super) fn title(anime: Anime, mode: Mode) -> Result<Option<Title>, InvalidId> {
    let audience = match (anime.is_adult, mode) {
        (Some(true), Mode::Adult) => Audience::Adult,
        (Some(false), Mode::General) => Audience::General,
        _ => return Ok(None),
    };
    let Some(item) = anime.format.and_then(|format| item(format, anime.episodes)) else {
        return Ok(None);
    };
    let Some((title, original_title)) = names(anime.title) else {
        return Ok(None);
    };

    let mut ids =
        std::collections::BTreeSet::from([ExternalId::new("anilist", &anime.id.to_string())?]);
    if let Some(mal) = anime.id_mal {
        ids.insert(ExternalId::new("mal", &mal.to_string())?);
    }

    let mut metadata = Metadata {
        title,
        original_title,
        synopsis: nonempty(anime.description),
        runtime_seconds: anime
            .duration
            .filter(|m| *m > 0)
            .and_then(|m| m.checked_mul(60)),
        rating: anime
            .average_score
            .filter(|score| *score <= 100)
            .map(|score| f64::from(score) / 10.0),
        poster: anime
            .cover_image
            .and_then(|cover| image(cover.extra_large).or_else(|| image(cover.large))),
        background: image(anime.banner_image),
        ..Metadata::default()
    };

    if let Some(start) = anime
        .start_date
        .filter(|start| start.year.is_some_and(|year| year > 0))
    {
        metadata.year = start.year;
        // A movie start date doesn't identify a theatrical, digital or disc release.
        if !matches!(item, Item::Media(_, MediaKind::Movie)) {
            metadata.releases.aired = full_date(&start);
        }
    }
    Ok(Some(Title {
        item,
        audience,
        anime: true,
        metadata,
        external_ids: ids,
    }))
}
