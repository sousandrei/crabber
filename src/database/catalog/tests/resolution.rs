use super::*;
use crate::media::Resolution::{Ambiguous, Created, Matched};

fn movie(ids: &[(&str, &str)]) -> Result<Title> {
    let mut result = title(Item::Media(MediaId::generate(), MediaKind::Movie));
    for &(system, value) in ids {
        result.external_ids.insert(ExternalId::new(system, value)?);
    }
    Ok(result)
}

#[tokio::test]
async fn mappings_outlive_metadata_and_refresh() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Database::open(&dir.path().join("catalog.db")).await?;
    let first = movie(&[("tmdb", "1")])?;
    let id = first.item.id();
    assert_eq!(db.resolve_or_insert(&first).await?, Created(id));

    let mut second = movie(&[("tmdb", "1"), ("imdb", "tt2")])?;
    second.metadata.title = "Updated".into();
    assert_eq!(db.resolve_or_insert(&second).await?, Matched(id));
    assert_eq!(db.title(id).await?.unwrap().metadata, first.metadata);

    let key = id.to_string();
    sqlx::query!("DELETE FROM title_metadata WHERE title_id = ?", key)
        .execute(&db.pool)
        .await?;
    let alias = movie(&[("imdb", "tt2")])?;
    assert_eq!(db.resolve_or_insert(&alias).await?, Matched(id));

    db.update_metadata(id, &second.metadata).await?;
    second.item = first.item;
    assert_eq!(db.title(id).await?, Some(second));
    db.close().await;
    Ok(())
}

#[tokio::test]
async fn conflicting_or_bridged_mappings_cannot_merge_records() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Database::open(&dir.path().join("catalog.db")).await?;
    let first = movie(&[("tmdb", "1"), ("imdb", "tt2")])?;
    let other = movie(&[("mal", "1")])?;
    for record in [&first, &other] {
        assert_eq!(
            db.resolve_or_insert(record).await?,
            Created(record.item.id())
        );
    }

    let conflict = movie(&[("tmdb", "1"), ("imdb", "tt3")])?;
    let bridge = movie(&[("tmdb", "1"), ("mal", "1")])?;
    for record in [&conflict, &bridge] {
        assert_eq!(db.resolve_or_insert(record).await?, Ambiguous);
    }
    for record in [first, other] {
        assert_eq!(db.title(record.item.id()).await?, Some(record));
    }
    db.close().await;
    Ok(())
}

#[tokio::test]
async fn shared_anime_links_do_not_merge_movies_series_or_audiences() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Database::open(&dir.path().join("catalog.db")).await?;
    let mut show = title(Item::Collection(
        CollectionId::generate(),
        CollectionKind::Series,
    ));
    show.anime = true;
    show.external_ids.insert(ExternalId::new("anilist", "1")?);
    show.external_ids.insert(ExternalId::new("anilist", "5")?);
    let mut film = movie(&[("anilist", "5")])?;
    film.anime = true;
    let mut restricted = movie(&[("anilist", "5")])?;
    restricted.audience = Audience::Adult;

    for record in [&show, &film, &restricted] {
        assert_eq!(
            db.resolve_or_insert(record).await?,
            Created(record.item.id())
        );
    }
    assert_eq!(db.resolve_or_insert(&film).await?, Matched(film.item.id()));
    db.close().await;
    Ok(())
}

#[tokio::test]
async fn concurrent_imports_share_one_identity() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Database::open(&dir.path().join("catalog.db")).await?;
    let a = movie(&[("tmdb", "1")])?;
    let b = movie(&[("tmdb", "1")])?;
    let results = tokio::try_join!(db.resolve_or_insert(&a), db.resolve_or_insert(&b))?;
    assert!(matches!(results, (Created(x),Matched(y)) | (Matched(y),Created(x)) if x == y));
    db.close().await;
    Ok(())
}
