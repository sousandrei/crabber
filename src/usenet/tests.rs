mod library;
mod ongoing;
mod recovery;
mod retention;
use super::*;
use crate::{
    media::{Audience, Item, MediaKind, Title as CatalogTitle},
    scheduler::SchedulerMetrics,
    torrents::Episode,
};
use std::collections::BTreeMap;

use super::reconcile::failed;

#[test]
fn only_confirmed_release_failures_request_replacement() {
    assert_eq!(
        super::reconcile::replacement_reason(
            "Aborted, cannot be completed - https://sabnzbd.org/not-complete"
        ),
        Some("Missing Usenet articles")
    );
    for reason in [
        "Repair failed, not enough repair blocks",
        "Aborted, cannot be completed",
        "Abgebrochen - https://sabnzbd.org/not-complete",
    ] {
        assert_eq!(failed(reason), "Needs replacement");
    }

    for reason in [
        "Disk full",
        "Access denied",
        "Server unavailable",
        "Aborted, encryption detected",
        "Authentication failed",
        "Unknown",
    ] {
        assert_eq!(failed(reason), "Failed");
    }
}

fn selection(id: MediaId) -> Title {
    Title {
        id,
        season: Some(1),
        episode: Some(1),
        output: None,
        stamp: None,
    }
}

#[test]
fn sab_renamed_video_requires_one_unambiguous_output_and_one_title() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let storage = Storage::new(&Settings {
        complete: dir.path().into(),
        remote: Some("/complete".into()),
        url: String::new(),
        key: String::new(),
    })?;
    let name = "crabber-01a2b95b-63f4-759f-baf7-f4e9dcbba070";
    let reported = format!("/complete/{name}");
    let folder = dir.path().join(name);
    std::fs::create_dir(&folder)?;
    let video = folder.join(format!("{name}.mkv"));
    std::fs::write(&video, b"video")?;
    std::fs::write(folder.join(format!("{name}.nfo")), b"metadata")?;
    let mut titles = [
        selection(MediaId::generate()),
        selection(MediaId::generate()),
    ];
    titles[1].episode = Some(2);
    assert!(matches!(
        storage.verify(name, &reported, &mut titles),
        Err(Error::Coverage)
    ));

    let reported = format!("{reported}/{name}.mkv");
    storage.verify(name, &reported, &mut titles[..1])?;
    assert!(!storage.missing(name, &titles[..1])?);
    let other = folder.join("Other.S01E02.mkv");
    std::fs::write(&other, b"other")?;
    assert!(matches!(
        storage.verify(name, &reported, &mut titles[..1]),
        Err(Error::Coverage)
    ));
    std::fs::remove_file(video)?;
    let reported = format!("/complete/{name}");
    assert!(matches!(
        storage.verify(name, &reported, &mut titles[..1]),
        Err(Error::Coverage)
    ));
    Ok(())
}

#[test]
fn verify_remote_paths_and_preserve_unowned_or_replaced_files() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let pack = dir.path().join("crabber-abc");
    std::fs::create_dir(&pack)?;
    let video = pack.join("Show.S01E01.mkv");
    let spare = pack.join("sample.mkv");
    std::fs::write(&video, b"first")?;
    std::fs::write(&spare, b"keep")?;

    for remote in ["/var/data", r"D:\Complete", r"\\nas\library"] {
        let storage = Storage::new(&Settings {
            complete: dir.path().into(),
            remote: Some(remote.into()),
            url: String::new(),
            key: String::new(),
        })?;
        let mut titles = [selection(MediaId::generate())];
        for suffix in [
            "-other/crabber-abc",
            "/crabber-abc/../foreign",
            "/crabber-abc2",
        ] {
            assert!(
                storage
                    .verify("crabber-abc", &format!("{remote}{suffix}"), &mut titles)
                    .is_err()
            );
        }
        storage.verify("crabber-abc", &format!("{remote}/crabber-abc"), &mut titles)?;
        std::fs::rename(&video, pack.join("old"))?;
        std::fs::write(&video, b"other")?;
        assert!(storage.cleanup("crabber-abc", &titles).is_err());
        assert_eq!(std::fs::read(&video)?, b"other");
        std::fs::remove_file(&video)?;
        std::fs::rename(pack.join("old"), &video)?;
        assert_eq!(std::fs::read(&spare)?, b"keep");
        let empty = tempfile::tempdir()?;
        let remounted = Storage::new(&Settings {
            complete: empty.path().into(),
            remote: Some(remote.into()),
            url: String::new(),
            key: String::new(),
        })?;
        assert!(matches!(
            remounted.cleanup("crabber-abc", &titles),
            Err(Error::Unsafe)
        ));
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires isolated SABnzbd and synthetic NNTP fixture"]
async fn sabnzbd_lifecycle() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("db");
    let db = Arc::new(Database::open(&path).await?);
    let id = episode(&db).await?;
    run_live(db, id).await?;
    ongoing::pack(&dir.path().join("pack.db")).await
}

async fn episode(db: &Database) -> anyhow::Result<MediaId> {
    let id = MediaId::generate();
    db.resolve_or_insert(&CatalogTitle {
        item: Item::Media(id, MediaKind::Episode),
        audience: Audience::General,
        anime: false,
        metadata: crate::media::Metadata {
            title: "Episode".into(),
            ..Default::default()
        },
        external_ids: std::collections::BTreeSet::new(),
    })
    .await?;
    Ok(id)
}

async fn live_client(db: &Arc<Database>) -> anyhow::Result<(Scheduler, Manager)> {
    let mut registry = crate::metrics::registry();
    let mut scheduler = Scheduler::new(db.clone(), SchedulerMetrics::register(&mut registry));
    let metrics = crabber_http::Metrics::register(&mut registry);
    let complete = PathBuf::from(std::env::var("SAB_TEST_COMPLETE")?);
    let settings = Settings {
        url: format!(
            "http://127.0.0.1:{}",
            std::env::var("SAB_TEST_PORT")?.parse::<u16>()?
        ),
        key: std::env::var("SAB_TEST_KEY")?,
        complete,
        remote: None,
    };
    let manager = Manager::register(db.clone(), Some(settings), &metrics, &mut scheduler)
        .await?
        .unwrap();
    Ok((scheduler, manager))
}

async fn run_live(db: Arc<Database>, id: MediaId) -> anyhow::Result<()> {
    let (mut scheduler, manager) = live_client(&db).await?;
    let complete = manager.folder();
    let source = ongoing::sources().await?;
    let (job, selection) = crate::acquisition::tests::acquire(
        &db,
        &mut scheduler,
        source,
        &[id],
        None,
        Some(manager.clone()),
    )
    .await?;
    let (_shutdown, rx) = tokio::sync::watch::channel(());
    let app = crate::rpc::routes(rx).layer(axum::Extension(manager.clone()));
    let rpc = crate::rpc::services::crabber::v1::DownloadServiceClient::new(
        connectrpc::client::ServiceTransport::new(app),
        connectrpc::client::ClientConfig::new("http://localhost".parse()?),
    );
    let mut view = rpc
        .watch_downloads(crate::rpc::messages::crabber::v1::WatchDownloadsRequest {
            media_id: Some(id.to_string()),
            ..Default::default()
        })
        .await?;
    let (stop, rx) = tokio::sync::oneshot::channel();
    let worker = tokio::spawn(scheduler.run(rx));
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        while let Some(message) = view.message().await? {
            let snapshot = message.to_owned_message();
            if let Some(d) = snapshot.downloads.first()
                && d.progress.is_set()
            {
                assert_eq!(d.id, job);
                let p = &d.progress;
                eprintln!("{}", p.state);
                if p.state == "Completed" {
                    return Ok::<_, anyhow::Error>(());
                }
            }
        }
        anyhow::bail!("lost progress");
    })
    .await??;
    drop(view);
    let job = reacquire_missing(&manager, &db, id, &job, complete).await?;
    let folder = complete.join(format!("crabber-{job}"));
    let video = folder.join("Fixture.S01E01.mkv");
    assert_eq!(std::fs::read(&video)?, vec![b'A'; 16384]);
    let extra = folder.join("keep.txt");
    std::fs::write(&extra, b"keep")?;
    assert_eq!(manager.removal_preview(&job).await?, [id]);
    crate::acquisition::tests::rpc::remove(&selection, &job, &[id]).await?;
    ongoing::removed(&db, &job).await?;
    assert!(!video.exists());
    assert_eq!(std::fs::read(extra)?, b"keep");
    assert!(!db.wanted_without_transfer(id).await?);
    ongoing::next_episode(&manager, id, &selection).await?;
    stop.send(()).unwrap();
    worker.await?;
    db.close().await;
    Ok(())
}

async fn reacquire_missing(
    manager: &Manager,
    db: &Database,
    title: MediaId,
    job: &str,
    root: &std::path::Path,
) -> anyhow::Result<String> {
    let request = db.request_for(title).await?.unwrap();
    let remote = db.nzb_job(job).await?.unwrap().client_id.unwrap();
    let video = root
        .join(format!("crabber-{job}"))
        .join("Fixture.S01E01.mkv");
    assert_eq!(std::fs::read(&video)?, vec![b'A'; 16384]);

    manager.client.remove(&remote, true).await?;
    manager.refresh(job).await?;
    assert_eq!(db.current_transfer(&request).await?.unwrap().id, job);
    assert!(video.exists());

    std::fs::remove_file(video)?;
    let _viewer = manager.observe(View::Title(title)).await?;
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        loop {
            if let Some(new) = db.current_transfer(&request).await?
                && new.id != job
                && new.state == "Completed"
            {
                return Ok::<_, anyhow::Error>(new.id);
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
    })
    .await?
}

#[tokio::test]
async fn confirmed_removal_wakes_only_space_blocked_searches() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Database::open(&dir.path().join("db")).await?;
    let future = time::OffsetDateTime::now_utc().unix_timestamp() + 7200;
    for key in ["waiting", "future"] {
        let id = episode(&db).await?;
        db.request_media(key, "{}", &[id]).await?;
        db.schedule_job("acquisition", key, future, None, true)
            .await?;
    }
    db.save_progress("waiting", r#"{"shortage":[80,20]}"#)
        .await?;
    let removed = episode(&db).await?;
    db.request_media("done", "{}", &[removed]).await?;
    db.reserve_nzb("one", &[selection(removed)]).await?;
    db.update_nzb("one", "remote", "Downloading", &[]).await?;
    assert!(db.remove_nzb("one", &[removed], None).await?);
    assert_eq!(db.upcoming_jobs(1).await?[0].next_run, future);

    db.finish_nzb("one").await?;
    let jobs = db.upcoming_jobs(2).await?;
    assert_eq!(jobs[0].scope, "waiting");
    assert!(jobs[0].next_run < future);
    assert_eq!(jobs[1].next_run, future);
    assert_eq!(db.reserve_space("waiting", 80, 20, "{}", None).await?, 20);
    Ok(())
}
