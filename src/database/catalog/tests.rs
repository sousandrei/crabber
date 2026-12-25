mod anime;
mod resolution;
mod series;
use super::*;
use crate::media::{
    Audience, CollectionId, CollectionKind, MediaId, MediaKind, Membership, Metadata, ReleaseDates,
};

fn title(item: Item) -> Title {
    Title {
        item,
        audience: Audience::General,
        anime: false,
        metadata: Metadata {
            title: "Test".into(),
            ..Metadata::default()
        },
        external_ids: BTreeSet::new(),
    }
}

#[tokio::test]
async fn metadata_and_ids_survive_reopening() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("catalog.db");
    let db = Database::open(&path).await?;
    let mut movie = title(Item::Media(MediaId::generate(), MediaKind::Movie));
    movie.anime = true;
    movie.external_ids.insert(ExternalId::new("TMDB", "129")?);
    movie
        .external_ids
        .insert(ExternalId::new("imdb", "tt0245429")?);
    movie.metadata = Metadata {
        title: "Spirited Away".into(),
        original_title: Some("千と千尋の神隠し".into()),
        original_language: Some("ja".into()),
        year: Some(2001),
        runtime_seconds: Some(7500),
        rating: Some(8.5),
        releases: ReleaseDates {
            theatrical: Some(time::Date::from_ordinal_date(2001, 201)?),
            digital: Some(time::Date::from_ordinal_date(2019, 350)?),
            released: Some(time::Date::from_ordinal_date(2002, 100)?),
            ..ReleaseDates::default()
        },
        ..Metadata::default()
    };

    db.resolve_or_insert(&movie).await?;
    db.close().await;
    let db = Database::open(&path).await?;
    let stored = db.title(movie.item.id()).await?.unwrap();
    assert_eq!(stored.metadata.display_title(), "千と千尋の神隠し");
    assert_eq!(stored, movie);
    db.close().await;
    Ok(())
}

#[tokio::test]
async fn stored_kinds_control_membership_and_order_is_per_collection() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Database::open(&dir.path().join("catalog.db")).await?;
    let series = CollectionId::generate();
    let season = CollectionId::generate();
    let episode = Item::Media(MediaId::generate(), MediaKind::Episode);
    let show = Item::Collection(series, CollectionKind::Series);
    let group = Item::Collection(season, CollectionKind::Season);
    for item in [show, group, episode] {
        db.resolve_or_insert(&title(item)).await?;
    }

    let link = Membership::new(show, group, Some(1))?;
    let direct = Membership::new(show, episode, Some(2))?;
    let nested = Membership::new(group, episode, Some(8))?;
    db.set_membership(direct).await?;
    db.set_membership(link).await?;
    db.set_membership(nested).await?;
    assert_eq!(db.members(series).await?, [link, direct]);

    db.set_membership(Membership::new(show, episode, Some(0))?)
        .await?;
    assert_eq!(db.members(series).await?[0].member, episode.id());
    assert_eq!(db.members(season).await?, [nested]);

    let cycle = Membership {
        parent: season,
        member: show.id(),
        position: None,
    };
    assert!(matches!(
        db.set_membership(cycle).await,
        Err(CatalogError::Membership(_))
    ));
    assert_eq!(db.members(season).await?, [nested]);
    db.close().await;
    Ok(())
}
