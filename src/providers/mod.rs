pub mod anilist;
pub mod radarr;
pub mod skyhook;
pub mod tmdb;
pub mod whisparr;

use time::{Date, format_description::well_known::Iso8601};

use crate::{
    CatalogError, Database,
    media::{Audience, Resolution, Title},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Mode {
    #[default]
    General,
    Adult,
}

#[derive(Debug)]
pub enum ProviderResult<T> {
    Stored(T),
    /// Display separately. Its provisional ID does not refer to a stored title.
    Ambiguous(Box<Title>),
}

enum Source {
    List,
    Details,
}

async fn store(
    db: &Database,
    title: Title,
    source: Source,
) -> Result<Option<ProviderResult<Title>>, CatalogError> {
    store_for(db, title, source, Mode::General).await
}

async fn store_for(
    db: &Database,
    title: Title,
    source: Source,
    mode: Mode,
) -> Result<Option<ProviderResult<Title>>, CatalogError> {
    let expected = match mode {
        Mode::General => Audience::General,
        Mode::Adult => Audience::Adult,
    };
    if title.audience != expected {
        return Ok(None);
    }

    let result = match db.resolve_or_insert(&title).await? {
        Resolution::Created(_) => ProviderResult::Stored(title),
        Resolution::Ambiguous => ProviderResult::Ambiguous(Box::new(title)),
        Resolution::Matched(id) => {
            let mut stored = db.title(id).await?.ok_or(CatalogError::MissingTitle)?;
            // Sparse lists must not replace previously fetched details.
            if matches!(source, Source::Details) || stored.metadata.title.is_empty() {
                db.update_metadata(id, &title.metadata).await?;
                stored.metadata = title.metadata;
            }
            ProviderResult::Stored(stored)
        }
    };
    Ok(Some(result))
}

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
