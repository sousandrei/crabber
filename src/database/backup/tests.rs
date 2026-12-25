use super::*;
use crate::database::Database;

#[tokio::test]
async fn daily_snapshots_survive_restarts_and_keep_only_seven_days() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("crabber.db");
    let db = Database::open(&path).await?;
    let today = OffsetDateTime::now_utc().date();
    let directory = dir.path().join("backups/daily/crabber.db");

    daily(&path, today - time::Duration::days(7)).await?;
    let unrelated = directory.join("notes.txt");
    fs::write(&unrelated, "keep").await?;
    for days in (0..7).rev() {
        daily(&path, today - time::Duration::days(days)).await?;
    }

    daily(&path, today).await?;
    assert!(unrelated.exists());
    assert_eq!(std::fs::read_dir(&directory)?.count(), 8);
    assert!(directory.join(format!("{today}.db")).is_file());
    let expired = today - time::Duration::days(7);
    assert!(!directory.join(format!("{expired}.db")).exists());
    db.close().await;
    Ok(())
}

#[tokio::test]
async fn manual_backup_works_with_live_database_and_does_not_create_a_missing_one() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("crabber.db");
    assert!(manual(&path).await.is_err());
    assert!(!path.exists());

    let db = Database::open(&path).await?;
    let saved = manual(&path).await?;
    let copy = Connection::open_with_flags(saved, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    assert!(copy.table_exists(None, "shared_settings")?);

    db.close().await;
    Ok(())
}
