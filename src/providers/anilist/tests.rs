use std::{num::NonZeroU16, time::Duration};

use serde_json::{from_value, json};

use super::*;
use crate::media::{Audience, CollectionKind, ExternalId, Item, MediaKind};

#[tokio::test]
async fn global_enablement_and_response_audience_are_independent() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Arc::new(Database::open(&dir.path().join("anime.db")).await?);
    let metrics = Metrics::register(&mut crate::metrics::registry());
    let limits = Limits::metadata(NonZeroU16::MIN, Duration::ZERO);
    let mut provider = AniList::new(db.clone(), limits, &metrics)?;

    assert!(matches!(
        provider.search("", Mode::Adult).await,
        Err(Error::AdultDisabled)
    ));
    assert!(matches!(
        provider.details(NonZeroU32::MIN, Mode::Adult).await,
        Err(Error::AdultDisabled)
    ));
    provider.set_adult_enabled(true);
    assert!(provider.adult_filter(Mode::Adult)?);
    assert!(!provider.adult_filter(Mode::General)?);

    let mut data = json!({"id":8,"format":"OVA","episodes":1,"title":{"native":"Example"}});
    assert!(
        store(&db, from_value(data.clone())?, Mode::General)
            .await?
            .is_none()
    );
    data["isAdult"] = json!(true);
    assert!(
        store(&db, from_value(data.clone())?, Mode::General)
            .await?
            .is_none()
    );

    let Some(ProviderResult::Stored(title)) = store(&db, from_value(data)?, Mode::Adult).await?
    else {
        panic!("expected adult title");
    };
    assert_eq!(title.audience, Audience::Adult);
    assert!(matches!(title.item, Item::Media(_, MediaKind::Special)));
    db.close().await;
    Ok(())
}

#[tokio::test]
async fn anime_series_and_movie_resolve_independently_without_synthetic_episodes()
-> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Database::open(&dir.path().join("anime.db")).await?;
    let series = json!({
        "id":1, "idMal":1,"format":"TV","episodes":26,"isAdult":false,
        "title":{"native":"カウボーイビバップ","romaji":"Cowboy Bebop"},
        "startDate":{"year":1998,"month":4,"day":3},"duration":25,"averageScore":86,
        "coverImage":{"large":"https://img/p"}
    });
    let Some(ProviderResult::Stored(show)) =
        store(&db, from_value(series.clone())?, Mode::General).await?
    else {
        panic!("expected series");
    };
    let Item::Collection(id, CollectionKind::Series) = show.item else {
        panic!("expected a series")
    };
    assert_eq!(db.members(id).await?, []);
    assert_eq!(show.metadata.display_title(), "カウボーイビバップ");
    assert_eq!(show.metadata.rating, Some(8.6));
    assert_eq!(show.metadata.runtime_seconds, Some(1500));
    assert_eq!(
        show.metadata.releases.aired.unwrap().to_string(),
        "1998-04-03"
    );
    assert_eq!(show.metadata.poster.as_deref(), Some("https://img/p"));
    assert!(show.external_ids.contains(&ExternalId::new("mal", "1")?));

    let repeat = store(&db, from_value(series)?, Mode::General).await?;
    assert!(matches!(repeat,Some(ProviderResult::Stored(t)) if t.item == show.item));

    let film = json!({"id":5,"format":"MOVIE","isAdult":false,"title":{"english":"Movie"},"startDate":{"year":2001}});
    let Some(ProviderResult::Stored(movie)) = store(&db, from_value(film)?, Mode::General).await?
    else {
        panic!("expected movie");
    };
    assert!(matches!(movie.item, Item::Media(_, MediaKind::Movie)));
    assert_eq!(movie.metadata.year, Some(2001));
    assert_eq!(movie.metadata.releases.theatrical, None);
    db.close().await;
    Ok(())
}
