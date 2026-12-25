use radarr::Movie;
use time::{Date, format_description::well_known::Iso8601};

use super::Error;
use crate::media::{Audience, ExternalId, Item, MediaId, MediaKind, Metadata, ReleaseDates, Title};

fn nonempty(value: Option<String>) -> Option<String> {
    value.filter(|text| !text.trim().is_empty())
}

fn date(value: Option<&str>) -> Option<Date> {
    let day = value?.split('T').next()?;
    Date::parse(day, &Iso8601::DATE)
        .ok()
        .filter(|d| d.year() > 1)
}

fn imdb(value: &str) -> bool {
    value.strip_prefix("tt").is_some_and(|digits| {
        !digits.is_empty()
            && digits.bytes().all(|b| b.is_ascii_digit())
            && digits.bytes().any(|b| b != b'0')
    })
}

pub(super) fn normalize(movie: Movie) -> Result<Title, Error> {
    let mut ids =
        std::collections::BTreeSet::from([ExternalId::new("tmdb", &movie.tmdb_id.to_string())?]);
    if let Some(id) = movie
        .imdb_id
        .as_deref()
        .map(str::trim)
        .filter(|id| imdb(id))
    {
        ids.insert(ExternalId::new("imdb", id)?);
    }

    let original_title = nonempty(movie.original_title);
    let title = nonempty(movie.title)
        .or_else(|| original_title.clone())
        .ok_or(Error::MissingTitle)?;
    let mut metadata = Metadata {
        title,
        original_title,
        original_language: nonempty(movie.original_language),
        synopsis: nonempty(movie.overview),
        year: movie.year.filter(|year| *year > 0),
        runtime_seconds: movie
            .runtime
            .filter(|m| *m > 0)
            .and_then(|m| m.checked_mul(60)),
        rating: movie
            .ratings
            .unwrap_or_default()
            .into_iter()
            .find(|r| {
                r.origin.eq_ignore_ascii_case("tmdb")
                    && r.count != Some(0)
                    && (0.0..=10.0).contains(&r.value)
            })
            .map(|r| r.value),
        releases: ReleaseDates {
            theatrical: date(movie.in_cinema.as_deref()),
            digital: date(movie.digital_release.as_deref()),
            physical: date(movie.physical_release.as_deref()),
            aired: None,
        },
        ..Metadata::default()
    };

    for image in movie.images.unwrap_or_default() {
        let slot = match image.cover_type.as_str() {
            "Poster" => &mut metadata.poster,
            "Fanart" => &mut metadata.background,
            _ => continue,
        };
        if slot.is_none() && image.url.starts_with("https://") {
            *slot = Some(image.url);
        }
    }

    Ok(Title {
        item: Item::Media(MediaId::generate(), MediaKind::Movie),
        audience: match movie.softcore {
            Some(true) => Audience::Adult,
            Some(false) => Audience::General,
            None => Audience::Unknown,
        },
        anime: false,
        metadata,
        external_ids: ids,
    })
}
