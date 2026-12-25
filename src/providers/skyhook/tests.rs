use serde_json::{from_value, json};

use super::*;
use crate::media::{CollectionKind, ExternalId, Item, MediaKind};

#[tokio::test]
async fn search_and_repeated_import_share_ordered_identities() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Database::open(&dir.path().join("series.db")).await?;
    let mut show = json!({
        "tvdbId":76885, "tmdbId":30991, "imdbId":"tt0213338",
        "title":"Cowboy Bebop", "originalTitle":"カウボーイビバップ", "originalLanguage":"jpn",
        "aniListIds":[1,5], "malIds":[1,5], "anidbIds":[23,219],
        "firstAired":"1998-04-03", "genres":["Anime"], "runtime":25,
        "images":[{"coverType":"Poster","url":"https://img/p"}],
        "rating":{"value":"8.5","count":20}, "seasons":[{"seasonNumber":1,"year":1998}]
    });
    let results = store_search(&db, vec![from_value(show.clone())?]).await?;
    let [ProviderResult::Stored(first)] = &results[..] else {
        panic!("expected a series")
    };
    assert_eq!(first.metadata.display_title(), "カウボーイビバップ");
    assert_eq!(first.metadata.original_language.as_deref(), Some("jpn"));
    assert_eq!(first.metadata.year, Some(1998));
    assert_eq!(first.metadata.poster.as_deref(), Some("https://img/p"));
    assert_eq!(first.metadata.rating, Some(8.5));
    assert!(
        first
            .external_ids
            .contains(&ExternalId::new("anilist", "5")?)
    );
    assert!(
        first
            .external_ids
            .contains(&ExternalId::new("anilist", "1")?)
    );
    let Item::Collection(id, _) = first.item else {
        panic!("expected collection")
    };
    assert_eq!(db.members(id).await?, []);

    show["episodes"] = json!([
        {"tvdbId":21,"seasonNumber":1,"episodeNumber":2,"title":"Second"},
        {"tvdbId":20,"seasonNumber":1,"episodeNumber":1,"airDate":"1998-04-03","runtime":25},
        {"tvdbId":22,"seasonNumber":0,"episodeNumber":3},
        {"tvdbId":21,"seasonNumber":1,"episodeNumber":2}
    ]);
    let Some(ProviderResult::Stored(series)) =
        store_details(&db, from_value(show.clone())?).await?
    else {
        panic!("expected details")
    };
    assert_eq!(series.title.item, first.item);
    assert_eq!(db.members(id).await?.len(), 2);
    let specials = &series.seasons[&0];
    assert!(matches!(
        specials.title.item,
        Item::Collection(_, CollectionKind::Specials)
    ));
    assert!(matches!(
        specials.episodes[0].1.item,
        Item::Media(_, MediaKind::Special)
    ));

    let regular = &series.seasons[&1];
    let Item::Collection(group, _) = regular.title.item else {
        panic!("expected season")
    };
    let [(1, pilot), (2, _)] = &regular.episodes[..] else {
        panic!("expected two ordered episodes")
    };
    assert!(pilot.anime);
    assert_eq!(pilot.metadata.runtime_seconds, Some(1500));
    assert_eq!(
        pilot.metadata.releases.aired.unwrap().to_string(),
        "1998-04-03"
    );
    assert_eq!(db.members(group).await?[0].member, pilot.item.id());

    show["episodes"][1]["title"] = json!("Pilot");
    let Some(ProviderResult::Stored(refreshed)) = store_details(&db, from_value(show)?).await?
    else {
        panic!("expected refresh")
    };
    assert_eq!(refreshed.seasons[&1].title.item, regular.title.item);
    let updated = &refreshed.seasons[&1].episodes[0].1;
    assert_eq!(updated.item, pilot.item);
    assert_eq!(updated.metadata.title, "Pilot");
    assert_eq!(db.members(group).await?.len(), 2);
    db.close().await;
    Ok(())
}

#[tokio::test]
async fn seasons_are_scoped_and_flagged_results_are_excluded() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Database::open(&dir.path().join("series.db")).await?;
    let mut groups = std::collections::BTreeSet::new();
    for id in [1, 2] {
        let show = json!({"tvdbId":id,"title":"Series","seasons":[{"seasonNumber":1}]});
        let Some(ProviderResult::Stored(series)) = store_details(&db, from_value(show)?).await?
        else {
            panic!("expected series")
        };
        groups.insert(series.seasons[&1].title.item.id());
    }
    assert_eq!(groups.len(), 2);

    let adult = json!({"tvdbId":3,"title":"Restricted","genres":["Adult"]});
    assert!(
        store_search(&db, vec![from_value(adult.clone())?])
            .await?
            .is_empty()
    );
    assert!(store_details(&db, from_value(adult)?).await?.is_none());
    db.close().await;
    Ok(())
}

#[test]
fn rejects_conflicting_official_numbers() -> anyhow::Result<()> {
    let episodes = from_value(json!([
        {"tvdbId":1,"seasonNumber":1,"episodeNumber":1},
        {"tvdbId":1,"seasonNumber":1,"episodeNumber":2}
    ]))?;
    assert!(matches!(
        seasons::group(NonZeroU32::MIN, false, vec![], episodes),
        Err(Error::ConflictingEpisode)
    ));
    Ok(())
}
