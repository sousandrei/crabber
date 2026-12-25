use super::*;
use crate::media::{Season, Series};

#[tokio::test]
async fn episode_conflict_rolls_back_parent_refresh_and_new_season() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Database::open(&dir.path().join("series.db")).await?;
    let mut show = title(Item::Collection(
        CollectionId::generate(),
        CollectionKind::Series,
    ));
    show.external_ids.insert(ExternalId::new("tvdb", "1")?);
    db.resolve_or_insert(&show).await?;

    let mut episode = title(Item::Media(MediaId::generate(), MediaKind::Episode));
    episode.external_ids.insert(ExternalId::new("tvdb", "2")?);
    episode
        .external_ids
        .insert(ExternalId::new("imdb", "tt123")?);
    db.resolve_or_insert(&episode).await?;

    let mut updated = show.clone();
    updated.metadata.title = "Updated".into();
    episode
        .external_ids
        .insert(ExternalId::new("imdb", "tt456")?);
    let season = title(Item::Collection(
        CollectionId::generate(),
        CollectionKind::Season,
    ));
    let season_id = season.item.id();
    let series = Series {
        title: updated,
        seasons: [(
            1,
            Season {
                title: season,
                episodes: vec![(1, episode)],
            },
        )]
        .into(),
    };

    assert!(db.import_series(series).await?.is_none());
    assert_eq!(db.title(show.item.id()).await?, Some(show));
    assert!(db.title(season_id).await?.is_none());
    db.close().await;
    Ok(())
}
