use std::collections::BTreeSet;

use skyhook::{Image, Rating, Show};

use super::Error;
use crate::{
    media::{Audience, CollectionId, CollectionKind, ExternalId, InvalidId, Item, Metadata, Title},
    providers::{date, imdb, nonempty},
};

fn identifiers(show: &Show) -> Result<BTreeSet<ExternalId>, InvalidId> {
    let mut ids = BTreeSet::from([ExternalId::new("tvdb", &show.tvdb_id.to_string())?]);
    if let Some(id) = show.imdb_id.as_deref().map(str::trim).filter(|id| imdb(id)) {
        ids.insert(ExternalId::new("imdb", id)?);
    }

    for (system, values) in [
        ("tmdb", show.tmdb_id.as_slice()),
        ("tvmaze", show.tv_maze_id.as_slice()),
        ("anilist", show.ani_list_ids.as_slice()),
        ("mal", show.mal_ids.as_slice()),
        ("anidb", show.anidb_ids.as_slice()),
    ] {
        for &value in values {
            if value != 0 {
                ids.insert(ExternalId::new(system, &value.to_string())?);
            }
        }
    }
    Ok(ids)
}

pub(super) fn artwork(metadata: &mut Metadata, images: Vec<Image>) {
    for image in images {
        let slot = match image.cover_type.as_str() {
            "Poster" => &mut metadata.poster,
            "Fanart" => &mut metadata.background,
            _ => continue,
        };
        if slot.is_none() && image.url.starts_with("https://") {
            *slot = Some(image.url);
        }
    }
}

pub(super) fn broadcast(
    metadata: &mut Metadata,
    aired: Option<&str>,
    minutes: Option<u32>,
    rating: Option<Rating>,
) {
    metadata.releases.aired = date(aired);
    metadata.year = metadata.releases.aired.map(time::Date::year);
    metadata.runtime_seconds = minutes.filter(|m| *m > 0).and_then(|m| m.checked_mul(60));
    metadata.rating = rating
        .filter(|r| r.count != Some(0) && (0.0..=10.0).contains(&r.value))
        .map(|r| r.value);
}

pub(super) fn series_title(show: Show) -> Result<Option<Title>, Error> {
    let genre = |name: &str| show.genres.iter().any(|g| g.eq_ignore_ascii_case(name));
    if genre("adult") || genre("hentai") {
        return Ok(None);
    }

    let external_ids = identifiers(&show)?;
    let anime = genre("anime");
    let original_title = nonempty(show.original_title);
    let title = nonempty(show.title)
        .or_else(|| original_title.clone())
        .ok_or(Error::MissingTitle)?;
    let mut metadata = Metadata {
        title,
        original_title,
        original_language: nonempty(show.original_language),
        synopsis: nonempty(show.overview),
        ..Metadata::default()
    };
    broadcast(
        &mut metadata,
        show.first_aired.as_deref(),
        show.runtime,
        show.rating,
    );
    artwork(&mut metadata, show.images);

    Ok(Some(Title {
        item: Item::Collection(CollectionId::generate(), CollectionKind::Series),
        audience: Audience::General,
        anime,
        metadata,
        external_ids,
    }))
}
