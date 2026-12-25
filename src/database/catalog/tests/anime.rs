use super::*;
use crate::media::{Resolution, Series};

fn anime(id: &str) -> Result<Title> {
    let mut show = title(Item::Collection(
        CollectionId::generate(),
        CollectionKind::Series,
    ));
    show.external_ids.insert(ExternalId::new("anilist", id)?);
    show.anime = true;
    show.metadata.title = format!("Anime {id}");
    Ok(show)
}

fn linked() -> Result<Series> {
    let mut show = anime("1")?;
    show.external_ids.insert(ExternalId::new("anilist", "5")?);
    show.external_ids.insert(ExternalId::new("tvdb", "76885")?);
    show.metadata.title = "Secondary".into();
    show.metadata.poster = Some("https://img/p".into());
    Ok(Series {
        title: show,
        seasons: std::collections::BTreeMap::new(),
    })
}

#[tokio::test]
async fn anime_priority_survives_either_import_order_and_restart() -> anyhow::Result<()> {
    for anime_first in [true, false] {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("anime.db");
        let db = Database::open(&path).await?;
        let primary = anime("1")?;

        let expected = if anime_first {
            db.import_anime(&primary).await?;
            primary.item
        } else {
            let item = db.import_series(linked()?).await?.unwrap().title.item;
            assert_eq!(
                db.import_anime(&primary).await?,
                Resolution::Matched(item.id())
            );
            item
        };

        db.close().await;
        let db = Database::open(&path).await?;
        let show = db.import_series(linked()?).await?.unwrap().title;
        assert_eq!(show.item, expected);
        assert_eq!(show.metadata.title, "Anime 1");
        assert_eq!(show.metadata.poster.as_deref(), Some("https://img/p"));

        let mut related = anime("5")?;
        related.external_ids.insert(ExternalId::new("mal", "5")?);
        assert_eq!(db.import_anime(&related).await?, Resolution::Ambiguous);
        assert_eq!(db.title(expected.id()).await?, Some(show));

        related.item = Item::Media(MediaId::generate(), MediaKind::Movie);
        assert_eq!(
            db.import_anime(&related).await?,
            Resolution::Created(related.item.id())
        );
        db.close().await;
    }
    Ok(())
}
