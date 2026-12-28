use whisparr::{Entry, Id};

use crate::{
    media::{
        Audience, ExternalId, InvalidId, Item, MediaId, MediaKind, Metadata, ReleaseDates, Title,
    },
    providers::{date, nonempty},
};

pub(super) fn title(entry: Entry) -> Result<Title, InvalidId> {
    let (kind, external) = match entry.id {
        Id::Movie(id) => (MediaKind::Movie, ExternalId::new("tpdb", &id.to_string())?),
        Id::Scene(id) => (MediaKind::Scene, ExternalId::new("stash", &id.to_string())?),
    };

    let released =
        date(entry.release_date.as_deref()).or_else(|| date(entry.release_date_utc.as_deref()));
    let mut metadata = Metadata {
        title: entry.title,
        rating: entry
            .extras
            .scores()
            .find(|(source, _, _)| matches!(*source, "IMDb" | "TMDB"))
            .map(|(_, value, _)| value),
        synopsis: nonempty(entry.overview),
        year: entry
            .year
            .filter(|year| *year > 0)
            .or_else(|| released.map(time::Date::year)),
        runtime_seconds: entry
            .duration_minutes
            .filter(|m| *m > 0)
            .and_then(|m| m.checked_mul(60)),
        releases: ReleaseDates {
            released,
            ..ReleaseDates::default()
        },
        ..Metadata::default()
    };

    for image in entry.images {
        let slot = match image.cover_type.as_str() {
            "Poster" => &mut metadata.poster,
            "Screenshot" | "Fanart" => &mut metadata.background,
            _ => continue,
        };
        if slot.is_none() && image.url.starts_with("https://") {
            *slot = Some(image.url);
        }
    }

    Ok(Title {
        item: Item::Media(MediaId::generate(), kind),
        audience: Audience::Adult,
        anime: false,
        metadata,
        external_ids: [external].into(),
    })
}
