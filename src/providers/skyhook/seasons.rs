use std::{collections::BTreeMap, num::NonZeroU32};

use skyhook::Episode;

use super::{
    Error,
    normalize::{artwork, broadcast},
};
use crate::{
    media::{
        Audience, CollectionId, CollectionKind, ExternalId, InvalidId, Item, MediaId, MediaKind,
        Metadata, Season, Title,
    },
    providers::nonempty,
};

pub(super) fn group(
    series: NonZeroU32,
    anime: bool,
    seasons: Vec<skyhook::Season>,
    episodes: Vec<Episode>,
) -> Result<BTreeMap<u32, Season>, Error> {
    let mut groups = BTreeMap::new();
    for season in seasons {
        let number = season.season_number;
        let mut group = season_group(series, number, anime)?;
        group.title.metadata.year = season.year.filter(|year| *year > 0);
        artwork(&mut group.title.metadata, season.images);
        groups.entry(number).or_insert(group);
    }

    let mut positions = BTreeMap::new();
    for episode in episodes {
        let (season, number) = (episode.season_number, episode.episode_number);
        if let Some(previous) = positions.insert(episode.tvdb_id, (season, number)) {
            if previous != (season, number) {
                return Err(Error::ConflictingEpisode);
            }
            continue;
        }

        let group = match groups.entry(season) {
            std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(season_group(series, season, anime)?)
            }
        };
        group
            .episodes
            .push((number, episode_title(episode, anime)?));
    }

    for group in groups.values_mut() {
        group.episodes.sort_by_key(|(number, _)| *number);
    }
    Ok(groups)
}

fn season_group(series: NonZeroU32, number: u32, anime: bool) -> Result<Season, InvalidId> {
    let (kind, title) = if number == 0 {
        (CollectionKind::Specials, String::from("Specials"))
    } else {
        (CollectionKind::Season, format!("Season {number}"))
    };
    // Skyhook supplies no season ID. Scope each position to the series and ordering.
    let id = ExternalId::new("tvdb-season", &format!("{series}:official:{number}"))?;
    Ok(Season {
        title: Title {
            item: Item::Collection(CollectionId::generate(), kind),
            audience: Audience::General,
            anime,
            metadata: Metadata {
                title,
                ..Metadata::default()
            },
            external_ids: [id].into(),
        },
        episodes: Vec::new(),
    })
}

fn episode_title(episode: Episode, anime: bool) -> Result<Title, InvalidId> {
    let kind = if episode.season_number == 0 {
        MediaKind::Special
    } else {
        MediaKind::Episode
    };
    let id = ExternalId::new("tvdb", &episode.tvdb_id.to_string())?;
    let mut metadata = Metadata {
        title: nonempty(episode.title)
            .unwrap_or_else(|| format!("Episode {}", episode.episode_number)),
        synopsis: nonempty(episode.overview),
        background: episode.image.filter(|url| url.starts_with("https://")),
        ..Metadata::default()
    };
    broadcast(
        &mut metadata,
        episode.air_date.as_deref(),
        episode.runtime,
        episode.rating,
    );

    Ok(Title {
        item: Item::Media(MediaId::generate(), kind),
        audience: Audience::General,
        anime,
        metadata,
        external_ids: [id].into(),
    })
}
