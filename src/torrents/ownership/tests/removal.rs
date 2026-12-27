use std::{path::Path, time::Duration};

use super::*;

async fn pack(db: &Database, root: &Path) -> anyhow::Result<(Job, [MediaId; 2])> {
    std::fs::create_dir(root.join("incomplete"))?;
    std::fs::create_dir(root.join("shows"))?;
    let ids = [episode(db).await?, episode(db).await?];
    let (mut job, files) = plan(ids[0], ids[1])?.record(root.to_str().unwrap())?;
    db.reserve_torrent(&job, &files).await?;
    db.advance_torrent(&job, Stage::Managed).await?;
    job.stage = Stage::Managed;
    Ok((job, ids))
}

async fn missing_client() -> anyhow::Result<Client> {
    serve(Router::new().route("/api/v2/torrents/info", get(async || "[]"))).await
}

async fn record_complete(db: &Database, job: &Job) -> anyhow::Result<()> {
    let shows = Path::new(&job.completed);
    std::fs::write(shows.join("renamed.mkv"), [1; 10])?;
    std::fs::write(shows.join("S01E01.mkv"), [2; 10])?;
    let info = json!([{"hash": HASH, "state":"stalledUP", "tags":"crabber",
        "auto_tmm":false,"save_path":job.completed,"download_path":job.incomplete}])
    .to_string();
    let files = json!([
        {"index":0,"name":"renamed.mkv","priority":1,"size":10},
        {"index":1,"name":"sample.mkv","priority":0,"size":10},
        {"index":2,"name":"S01E01.mkv","priority":1,"size":10}
    ])
    .to_string();
    let client = serve(
        Router::new()
            .route("/api/v2/torrents/info", get(async move || info))
            .route("/api/v2/torrents/files", get(async move || files)),
    )
    .await?;
    reconcile(db, &client, HASH, &Roots::default()).await?;
    Ok(())
}

#[tokio::test]
async fn confirmed_pack_cleanup_survives_restart_and_preserves_unrelated_files()
-> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("db");
    let db = Arc::new(Database::open(&path).await?);
    let (job, ids) = pack(&db, dir.path()).await?;
    record_complete(&db, &job).await?;
    let shows = Path::new(&job.completed);
    std::fs::write(shows.join("unrelated.mkv"), b"keep")?;

    let mut runner = scheduler(&db);
    let manager = Manager::register(db.clone(), Some(missing_client().await?), &mut runner, None)
        .await?
        .unwrap();
    assert_eq!(manager.removal_preview(&job.id).await?, [ids[1], ids[0]]);
    assert!(matches!(
        manager.remove(&job.id, &ids[..1]).await,
        Err(Error::Confirmation)
    ));
    assert!(!db.removal_pending(&job.id).await?);
    manager.remove(&job.id, &ids).await?;
    assert!(db.removal_pending(&job.id).await?);
    drop(manager);
    drop(runner);
    db.close().await;

    let db = Arc::new(Database::open(&path).await?);
    let mut runner = scheduler(&db);
    let manager = Manager::register(db.clone(), Some(missing_client().await?), &mut runner, None)
        .await?
        .unwrap();
    let (stop, rx) = tokio::sync::oneshot::channel();
    let worker = tokio::spawn(runner.run(rx));
    tokio::time::timeout(Duration::from_secs(5), async {
        while db.torrent(HASH).await.unwrap().is_some() {
            tokio::task::yield_now().await;
        }
    })
    .await?;
    stop.send(()).unwrap();
    worker.await?;

    assert!(!manager.wanted_without_transfer(ids[0]).await?);
    assert!(!manager.wanted_without_transfer(ids[1]).await?);
    assert!(!shows.join("renamed.mkv").exists());
    assert!(!shows.join("S01E01.mkv").exists());
    assert_eq!(std::fs::read(shows.join("unrelated.mkv"))?, b"keep");
    db.close().await;
    Ok(())
}

#[tokio::test]
async fn external_removal_never_clears_intent_or_treats_offline_storage_as_absence()
-> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Database::open(&dir.path().join("db")).await?;
    let (job, ids) = pack(&db, dir.path()).await?;
    record_complete(&db, &job).await?;
    let client = missing_client().await?;
    reconcile(&db, &client, HASH, &Roots::default()).await?;
    assert!(db.torrent(HASH).await?.is_some());

    let shows = Path::new(&job.completed);
    let offline = dir.path().join("offline");
    std::fs::rename(shows, &offline)?;
    assert!(
        reconcile(&db, &client, HASH, &Roots::default())
            .await
            .is_err()
    );
    std::fs::create_dir(shows)?;
    assert!(matches!(
        reconcile(&db, &client, HASH, &Roots::default()).await,
        Err(Error::UnsafeOutput)
    ));
    std::fs::remove_dir(shows)?;
    assert!(db.torrent(HASH).await?.is_some());
    std::fs::rename(&offline, shows)?;
    std::fs::remove_file(shows.join("renamed.mkv"))?;
    std::fs::remove_file(shows.join("S01E01.mkv"))?;
    reconcile(&db, &client, HASH, &Roots::default()).await?;
    assert!(db.torrent(HASH).await?.is_none());
    for id in ids {
        assert!(db.wanted_without_transfer(id).await?);
    }
    db.close().await;
    Ok(())
}

#[tokio::test]
async fn stale_identity_blocks_cleanup_even_if_replacement_has_the_same_length()
-> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Database::open(&dir.path().join("db")).await?;
    let (job, ids) = pack(&db, dir.path()).await?;
    record_complete(&db, &job).await?;
    db.begin_removal(&job.id, &ids, None).await?;

    let file = Path::new(&job.completed).join("renamed.mkv");
    std::fs::rename(&file, dir.path().join("original"))?;
    std::fs::write(&file, [3; 10])?;
    let client = missing_client().await?;
    assert!(matches!(
        super::super::removal::cleanup(&db, &client, &job, &Roots::default()).await,
        Err(Error::UnsafeOutput)
    ));
    assert_eq!(std::fs::read(file)?, [3; 10]);
    assert!(db.removal_pending(&job.id).await?);
    db.close().await;
    Ok(())
}

#[test]
fn mapped_storage_rejects_lookalike_roots_and_mixed_job_paths() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let local = dir.path().to_str().unwrap();
    let roots = Roots::new(Some(crate::torrents::settings::Mapping {
        local: local.to_owned(),
        remote: "/data/".into(),
    }))?;
    let (mut job, _) =
        plan(MediaId::generate(), MediaId::generate())?.record(roots.remote(local)?)?;
    assert_eq!(
        Path::new(&roots.local(&job)?.completed),
        dir.path().join("shows")
    );

    assert!(roots.remote(&format!("{local}/other")).is_err());
    job.completed = "/data-other/shows".into();
    assert!(roots.local(&job).is_err());
    job.completed = "/data/shows".into();
    job.incomplete = "/data/incomplete/another-job".into();
    assert!(roots.local(&job).is_err());
    Ok(())
}

#[tokio::test]
async fn lost_torrent_keeps_verified_library_files_until_both_paths_are_gone() -> anyhow::Result<()>
{
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut db = Database::open(&root.join("db")).await?;
    db.media_root = Some(root.to_owned());
    let (job, _) = pack(&db, root).await?;
    record_complete(&db, &job).await?;

    let folder = root.join("library/shows");
    std::fs::create_dir_all(&folder)?;
    let mut pairs = Vec::new();
    for file in db.torrent_files(&job.id).await? {
        let Some(id) = file.title else { continue };
        let input = Path::new(&job.completed).join(&file.path);
        let output = folder.join(&file.path);
        let meta = input.metadata()?;
        let link = crate::database::publishing::Link {
            relative_path: format!("shows/{}", file.path),
            identity: serde_json::to_string(&(
                file_id::get_file_id(&input)?,
                meta.len(),
                meta.modified()?,
            ))?,
            source_stamp: file.stamp.unwrap(),
        };
        std::fs::hard_link(&input, &output)?;
        db.record_link(id, output.to_str().unwrap(), Some(&link))
            .await?;
        std::fs::remove_file(&input)?;
        pairs.push((input, output));
    }

    let client = missing_client().await?;
    reconcile(&db, &client, HASH, &Roots::default()).await?;
    assert!(db.torrent(HASH).await?.is_some());
    assert_eq!(pairs.len(), 2);
    for (input, output) in pairs {
        assert_eq!(
            file_id::get_file_id(&input)?,
            file_id::get_file_id(&output)?
        );
        std::fs::remove_file(input)?;
        std::fs::remove_file(output)?;
    }
    reconcile(&db, &client, HASH, &Roots::default()).await?;
    assert!(db.torrent(HASH).await?.is_none());
    db.close().await;
    Ok(())
}
