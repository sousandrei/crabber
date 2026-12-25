use super::*;
use crate::media::{Audience, ExternalId};
use serde_json::{from_value, json};

#[test]
fn normalizes_movie_fields_and_keeps_release_dates_distinct() -> anyhow::Result<()> {
    let movie = from_value(json!({
        "TmdbId":603, "ImdbId":"tt0133093", "Title":"The Matrix", "Softcore":false,
        "OriginalTitle":"Original", "OriginalLanguage":"en", "Runtime":136, "Year":1999,
        "Premier":"1999-03-24T00:00:00Z", "InCinema":"1999-03-31T00:00:00Z",
        "DigitalRelease":"2001-03-19T00:00:00Z", "PhysicalRelease":"1999-11-25T00:00:00Z",
        "Images":[{"CoverType":"Poster","Url":"https://img/p"},{"CoverType":"Fanart","Url":"https://img/b"}],
        "Ratings":[{"Origin":"Tmdb","Count":100,"Value":8.2}]
    }))?;

    let title = normalize(movie)?;
    assert!(
        title
            .external_ids
            .contains(&ExternalId::new("imdb", "tt0133093")?)
    );
    assert!(
        title
            .external_ids
            .contains(&ExternalId::new("tmdb", "603")?)
    );

    let m = title.metadata;
    assert_eq!(m.display_title(), "Original");
    assert_eq!(m.runtime_seconds, Some(8160));
    assert_eq!(m.rating, Some(8.2));
    assert_eq!(m.poster.as_deref(), Some("https://img/p"));
    assert_eq!(m.background.as_deref(), Some("https://img/b"));
    assert_eq!(m.releases.theatrical.unwrap().to_string(), "1999-03-31");
    assert_eq!(m.releases.digital.unwrap().to_string(), "2001-03-19");
    assert_eq!(m.releases.physical.unwrap().to_string(), "1999-11-25");
    Ok(())
}

#[test]
fn skips_placeholders_without_fabricating_data() -> anyhow::Result<()> {
    let movie = from_value(json!({
        "TmdbId": 1, "OriginalTitle": "映画", "Year": 0,
        "ImdbId": "tt0000000", "Runtime": u32::MAX,
        "InCinema": "bad", "PhysicalRelease": "0001-01-01"
    }))?;

    let title = normalize(movie)?;
    assert_eq!(title.audience, Audience::Unknown);
    assert_eq!(title.external_ids.len(), 1);
    assert_eq!(title.metadata.title, "映画");
    assert_eq!(title.metadata.runtime_seconds, None);
    assert_eq!(title.metadata.year, None);
    assert_eq!(
        title.metadata.releases,
        crate::media::ReleaseDates::default()
    );
    Ok(())
}

#[tokio::test]
async fn details_enrich_search_and_survive_sparse_feeds_and_conflicts() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Database::open(&dir.path().join("movies.db")).await?;

    let list = json!([
        {"TmdbId":1,"Title":"Movie","Softcore":false},
        {"TmdbId":2,"Title":"Restricted","Softcore":true},
        {"TmdbId":3,"Title":"Unknown"},
        {"TmdbId":4,"Softcore":false}
    ]);
    let results = store_list(&db, from_value(list.clone())?).await?;
    let [MovieResult::Stored(first)] = &results[..] else {
        panic!("expected one general title")
    };
    let id = first.item.id();

    let mut detail =
        json!({"TmdbId":1,"Title":"Movie","ImdbId":"tt123","Softcore":false,"Runtime":100});
    let title = normalize(from_value(detail.clone())?)?;
    let Some(MovieResult::Stored(updated)) = store(&db, title, Source::Details).await? else {
        panic!("expected matched details")
    };
    assert_eq!(updated.item.id(), id);
    assert_eq!(updated.metadata.runtime_seconds, Some(6000));

    detail["ImdbId"] = json!("tt456");
    let conflict = normalize(from_value(detail)?)?;
    assert!(matches!(
        store(&db, conflict, Source::Details).await?,
        Some(MovieResult::Ambiguous(_))
    ));

    let results = store_list(&db, from_value(list)?).await?;
    assert!(matches!(&results[..], [MovieResult::Stored(saved)] if saved == &updated));
    db.close().await;
    Ok(())
}
