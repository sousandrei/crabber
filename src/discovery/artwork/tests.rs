use super::*;
use crate::media::MediaId;

fn key() -> Key {
    Key {
        id: TitleId::Media(MediaId::generate()),
        mode: Mode::General,
        kind: Kind::Poster,
    }
}

#[tokio::test]
async fn disk_budget_persists_and_excludes_unmanaged_files() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().to_path_buf();
    let files = Files::new(path.clone(), 10);
    let first = key();
    let second = key();
    let fixture = || Image::parse(b"GIF89a".to_vec()).unwrap();
    files.save(first, fixture()).await?;
    assert!(matches!(files.read(first).await?, Some((_, true))));
    let other = Key {
        mode: Mode::Adult,
        ..first
    };
    assert!(files.read(other).await?.is_none());

    let unrelated = path.join("keep.img");
    std::fs::write(&unrelated, b"keep")?;
    let reopened = Files::new(path, 10);
    reopened.save(second, fixture()).await?;
    assert!(reopened.read(first).await?.is_none());
    assert!(reopened.read(second).await?.is_some());
    assert_eq!(std::fs::read(unrelated)?, b"keep");
    Ok(())
}

#[test]
fn rejects_active_content_and_error_pages() {
    assert!(Image::parse(b"<svg/>".to_vec()).is_none());
    assert!(Image::parse(b"<html>not an image</html>".to_vec()).is_none());
}

#[tokio::test]
async fn stale_artwork_is_served_and_only_one_refresh_is_queued() -> anyhow::Result<()> {
    use crate::{Database, discovery::Discovery, scheduler::SchedulerMetrics};
    let dir = tempfile::tempdir()?;
    let db = Arc::new(Database::open(&dir.path().join("db")).await?);
    let mut registry = crate::metrics::registry();
    let mut runner = Scheduler::new(db.clone(), SchedulerMetrics::register(&mut registry));
    let metrics = crabber_http::Metrics::register(&mut registry);
    let service = Discovery::register(db.clone(), &mut runner, &metrics, None)?;
    let entry = key();
    let bytes = b"GIF89a".to_vec();
    service
        .artwork
        .inner
        .files
        .save(entry, Image::parse(bytes.clone()).unwrap())
        .await?;
    let file = std::fs::File::options()
        .write(true)
        .open(db.artwork_directory().join(entry.filename()))?;
    file.set_modified(std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(60))?;
    drop(file);

    for _ in 0..2 {
        let image = service
            .artwork
            .get(entry.id, entry.kind, entry.mode)
            .await?
            .unwrap();
        assert_eq!(image.bytes, bytes);
    }
    assert_eq!(db.upcoming_jobs(2).await?.len(), 1);
    assert!(matches!(
        service.artwork.get(entry.id, entry.kind, Mode::Adult).await,
        Err(Error::AdultDisabled)
    ));
    db.close().await;
    Ok(())
}
