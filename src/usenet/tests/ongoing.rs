use super::*;
use crate::{
    acquisition::tests::{self as fixtures, rpc},
    media::{CollectionKind, Membership, TitleId},
};
use tokio::time::{Duration, sleep, timeout};

pub(super) async fn sources() -> anyhow::Result<crate::indexers::Settings> {
    let nzb = std::fs::read_to_string(std::env::var("SAB_TEST_NZB")?)?;
    let (mut sources, _) = fixtures::source(
        "nzbgeek",
        nzb.as_bytes().to_vec(),
        "Fixture.S01E01.1080p.WEB-DL",
    )
    .await?;
    let next = nzb.replace("fixture@test", "next@test");
    let (mut extra, _) =
        fixtures::source("nzbgeek", next.into_bytes(), "Fixture.S01E02.1080p.WEB-DL").await?;
    sources
        .sources
        .insert("second".into(), extra.sources.remove("fixture").unwrap());
    Ok(sources)
}

async fn completed(db: &Database, title: MediaId) -> anyhow::Result<String> {
    timeout(Duration::from_secs(60), async {
        loop {
            if let Some(key) = db.request_for(title).await?
                && let Some(job) = db.current_transfer(&key).await?
                && job.state == "Completed"
            {
                return Ok(job.id);
            }
            sleep(Duration::from_millis(100)).await;
        }
    })
    .await?
}

pub(super) async fn removed(db: &Database, job: &str) -> anyhow::Result<()> {
    timeout(Duration::from_secs(30), async {
        while db.nzb_job(job).await?.is_some() {
            sleep(Duration::from_millis(100)).await;
        }
        Ok(())
    })
    .await?
}

pub(super) async fn next_episode(
    manager: &Manager,
    first: MediaId,
    client: &rpc::Client,
) -> anyhow::Result<()> {
    let db = &manager.db;
    let (series, _, _) = db.episode_parent(first).await?.unwrap();
    let TitleId::Collection(group) = db.members(series).await?[0].member else {
        unreachable!()
    };
    let season = Item::Collection(group, CollectionKind::Season);
    let next = episode(db).await?;
    let title = TitleId::Media(next);
    let mut metadata = db.title(title).await?.unwrap().metadata;
    metadata.releases.aired = time::OffsetDateTime::now_utc().date().next_day();
    db.update_metadata(title, &metadata).await?;
    for (number, id) in [(1, first), (2, next)] {
        db.set_membership(Membership::new(
            season,
            Item::Media(id, MediaKind::Episode),
            Some(number),
        )?)
        .await?;
    }

    timeout(Duration::from_secs(10), async {
        while db.request_for(next).await?.is_none() {
            sleep(Duration::from_millis(50)).await;
        }
        Ok::<_, sqlx::Error>(())
    })
    .await??;
    assert!(db.wanted_without_transfer(next).await?);
    let _viewer = manager.observe(View::Title(next)).await?;
    metadata.releases.aired = Some(time::OffsetDateTime::now_utc().date());
    db.update_metadata(title, &metadata).await?;
    let job = completed(db, next).await?;
    let file = manager
        .folder()
        .join(format!("crabber-{job}/Fixture.S01E02.mkv"));
    assert_eq!(std::fs::read(&file)?, vec![b'B'; 16384]);
    assert!(db.selection(first).await?.is_none());
    rpc::remove(client, &job, &[next]).await?;
    removed(db, &job).await?;
    assert!(!file.exists());
    rpc::stop_empty_season(client, series, group).await?;
    Ok(())
}

pub(super) async fn pack(path: &std::path::Path) -> anyhow::Result<()> {
    let db = Arc::new(Database::open(path).await?);
    let ids = [episode(&db).await?, episode(&db).await?];
    let (mut scheduler, manager) = live_client(&db).await?;
    super::library::register(&manager, &mut scheduler).await?;
    let nzb = std::fs::read_to_string(std::env::var("SAB_TEST_NZB")?)?
        .replace("fixture@test", "pack@test");
    let (source, _) =
        fixtures::source("nzbgeek", nzb.into_bytes(), "Fixture.S01.1080p.WEB-DL").await?;
    let (job, client) = fixtures::acquire(
        &db,
        &mut scheduler,
        source,
        &ids,
        None,
        Some(manager.clone()),
    )
    .await?;
    let _viewer = manager.observe(View::Title(ids[0])).await?;
    let (stop, rx) = tokio::sync::oneshot::channel();
    let worker = tokio::spawn(scheduler.run(rx));
    assert_eq!(completed(&db, ids[0]).await?, job);
    let folder = manager.folder().join(format!("crabber-{job}"));
    let files = ["Fixture.S01E01.mkv", "Fixture.S01E02.mkv"].map(|name| folder.join(name));
    for (file, byte) in files.iter().zip(*b"AB") {
        assert_eq!(std::fs::read(file)?, vec![byte; 16384]);
    }
    super::library::verify(&db, &ids, true).await?;

    rpc::remove(&client, &job, &ids).await?;
    removed(&db, &job).await?;
    assert!(files.iter().all(|p| !p.exists()));
    super::library::verify(&db, &ids, false).await?;
    for id in ids {
        assert!(db.selection(id).await?.is_none());
    }
    stop.send(()).unwrap();
    worker.await?;
    db.close().await;
    Ok(())
}
