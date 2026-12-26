//! General homepage summaries. Full details stay with Radarr and Skyhook.
use time::{Date, OffsetDateTime};
use tmdb::{Client, Entry, Feed};

use super::{ProviderResult, Source, date, nonempty, store};
use crate::{
    CatalogError, Database,
    media::{
        Audience, CollectionId, CollectionKind, ExternalId, InvalidId, Item, MediaId, MediaKind,
        Metadata, ReleaseDates, Title,
    },
};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Http(#[from] crabber_http::Error),
    #[error(transparent)]
    Catalog(#[from] CatalogError),
    #[error(transparent)]
    Identifier(#[from] InvalidId),
}

pub(crate) async fn list(
    db: &Database,
    client: &Client,
    feed: Feed,
) -> Result<Vec<ProviderResult<Title>>, Error> {
    let tomorrow = OffsetDateTime::now_utc()
        .date()
        .next_day()
        .unwrap_or(Date::MAX);
    let entries = client.list(feed, tomorrow).await?;
    let mut titles = Vec::with_capacity(entries.len());

    for entry in entries {
        if let Some(title) = normalize(entry, feed, tomorrow)?
            && let Some(result) = store(db, title, Source::List).await?
        {
            titles.push(result);
        }
    }
    Ok(titles)
}

fn normalize(entry: Entry, feed: Feed, from: Date) -> Result<Option<Title>, Error> {
    let day = date(entry.release_date.as_deref());
    if matches!(feed, Feed::UpcomingMovies | Feed::UpcomingSeries) && day.is_none_or(|d| d < from) {
        return Ok(None);
    }

    let original_title = nonempty(entry.original_title);
    let Some(title) = nonempty(entry.title).or_else(|| original_title.clone()) else {
        return Ok(None);
    };
    let mut releases = ReleaseDates::default();
    let item = match feed {
        Feed::TrendingMovies | Feed::UpcomingMovies => {
            releases.released = day;
            Item::Media(MediaId::generate(), MediaKind::Movie)
        }
        Feed::TrendingSeries | Feed::UpcomingSeries => {
            releases.aired = day;
            Item::Collection(CollectionId::generate(), CollectionKind::Series)
        }
    };

    Ok(Some(Title {
        item,
        audience: Audience::General,
        anime: false,
        metadata: Metadata {
            title,
            original_title,
            original_language: nonempty(entry.original_language),
            synopsis: nonempty(entry.overview),
            year: day.map(Date::year),
            releases,
            poster: image(entry.poster_path.as_deref(), "w500"),
            background: image(entry.backdrop_path.as_deref(), "w1280"),
            ..Metadata::default()
        },
        external_ids: [ExternalId::new("tmdb", &entry.id.to_string())?].into(),
    }))
}

fn image(path: Option<&str>, size: &str) -> Option<String> {
    let file = path?.strip_prefix('/')?;
    let (name, extension) = file.rsplit_once('.')?;
    if [name, extension]
        .iter()
        .any(|part| part.is_empty() || !part.bytes().all(|b| b.is_ascii_alphanumeric()))
    {
        return None;
    }
    Some(format!("https://image.tmdb.org/t/p/{size}/{file}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upcoming_series_require_a_future_premiere() -> anyhow::Result<()> {
        let entry = || {
            serde_json::from_str::<Entry>(
                r#"{"id":42,"adult":false,"original_name":"Example","first_air_date":"2030-01-01","poster_path":"/abc.jpg","backdrop_path":"/../other"}"#,
            )
        };
        let from = Date::from_ordinal_date(2030, 1)?;
        let series = normalize(entry()?, Feed::UpcomingSeries, from)?.unwrap();
        assert!(matches!(
            series.item,
            Item::Collection(_, CollectionKind::Series)
        ));
        assert_eq!(series.metadata.releases.aired, Some(from));
        assert_eq!(
            series.metadata.poster.as_deref(),
            Some("https://image.tmdb.org/t/p/w500/abc.jpg")
        );
        assert!(series.metadata.background.is_none());
        assert!(normalize(entry()?, Feed::UpcomingSeries, from.next_day().unwrap())?.is_none());
        Ok(())
    }
}
