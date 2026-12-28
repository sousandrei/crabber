use std::{num::NonZeroU16, time::Duration};

use uuid::Uuid;
use whisparr::{Entry, Image};

use super::*;
use crate::media::{Audience, ExternalId, Item, MediaKind};

fn entry(id: Id) -> Entry {
    Entry {
        id,
        extras: whisparr::Extras::default(),
        title: "Test".into(),
        overview: None,
        year: Some(0),
        release_date: None,
        release_date_utc: Some("2021-06-07T00:00:00Z".into()),
        duration_minutes: Some(0),
        images: vec![Image {
            cover_type: "Screenshot".into(),
            url: "https://img/s".into(),
        }],
    }
}

#[tokio::test]
async fn requires_both_global_enablement_and_adult_mode() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Arc::new(Database::open(&dir.path().join("test.db")).await?);
    let metrics = Metrics::register(&mut crate::metrics::registry());
    let limits = Limits::metadata(NonZeroU16::MIN, Duration::ZERO);
    let mut provider = Whisparr::new(db.clone(), limits, &metrics)?;
    let id = Id::Scene(Uuid::from_u128(42));

    assert!(matches!(
        provider.search(Catalog::Movies, "", Mode::Adult).await,
        Err(Error::AdultDisabled)
    ));
    assert!(matches!(
        provider.details(id, Mode::Adult).await,
        Err(Error::AdultDisabled)
    ));
    provider.set_adult_enabled(true);
    assert!(provider.active(Mode::Adult)?);
    assert!(
        provider
            .search(Catalog::Scenes, "test", Mode::General)
            .await?
            .is_empty()
    );
    assert!(provider.details(id, Mode::General).await?.is_none());

    let title = normalize::title(entry(id))?;
    assert!(
        store_for(&db, title, Source::List, Mode::General)
            .await?
            .is_none()
    );
    db.close().await;
    Ok(())
}

#[tokio::test]
async fn same_uuid_in_different_catalogs_keeps_distinct_stable_ids() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Database::open(&dir.path().join("test.db")).await?;
    let key = Uuid::from_u128(42);
    let mut ids = std::collections::BTreeSet::new();

    for (id, kind, namespace) in [
        (Id::Movie(key), MediaKind::Movie, "tpdb"),
        (Id::Scene(key), MediaKind::Scene, "stash"),
    ] {
        let title = normalize::title(entry(id))?;
        assert_eq!(title.audience, Audience::Adult);
        assert!(matches!(title.item,Item::Media(_,k) if k == kind));
        assert!(
            title
                .external_ids
                .contains(&ExternalId::new(namespace, &key.to_string())?)
        );
        assert_eq!(title.metadata.runtime_seconds, None);
        assert_eq!(title.metadata.background.as_deref(), Some("https://img/s"));
        assert_eq!(title.metadata.year, Some(2021));
        assert_eq!(
            title.metadata.releases.released.unwrap().to_string(),
            "2021-06-07"
        );
        assert_eq!(title.metadata.releases.digital, None);

        let expected = title.item.id();
        ids.insert(expected);
        store_for(&db, title, Source::List, Mode::Adult).await?;
        let mut detail = entry(id);
        detail.duration_minutes = Some(42);
        let fresh = normalize::title(detail)?;
        let result = store_for(&db, fresh, Source::Details, Mode::Adult).await?;
        let Some(ProviderResult::Stored(stored)) = result else {
            panic!("expected stored title")
        };
        assert_eq!(stored.item.id(), expected);
        assert_eq!(stored.metadata.runtime_seconds, Some(2520));
        assert_eq!(db.title(expected).await?, Some(stored));
    }
    assert_eq!(ids.len(), 2);
    db.close().await;
    Ok(())
}
