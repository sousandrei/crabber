use super::*;

#[tokio::test]
async fn fresh_database_migrates_once_without_a_backup() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("app data/crabber.db");

    for _ in 0..2 {
        let db = Database::open(&path).await?;
        assert!(!pending(&db.pool).await?);
        db.close().await;
    }

    assert!(!path.with_file_name("backups").exists());
    Ok(())
}

#[tokio::test]
async fn existing_database_is_backed_up_before_migration() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("crabber.db");
    let old = rusqlite::Connection::open(&path)?;
    old.execute_batch("CREATE TABLE prior(id INTEGER); INSERT INTO prior VALUES (7);")?;
    drop(old);

    let db = Database::open(&path).await?;
    db.close().await;

    let snapshot = fs::read_dir(dir.path().join("backups/migrations"))
        .await?
        .next_entry()
        .await?
        .unwrap();
    let saved = rusqlite::Connection::open(snapshot.path())?;
    assert_eq!(
        saved.query_row("SELECT id FROM prior", [], |row| row.get::<_, i64>(0))?,
        7
    );
    assert!(!saved.table_exists(None, "_sqlx_migrations")?);
    Ok(())
}

#[tokio::test]
async fn failed_backup_blocks_migrations() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("crabber.db");
    rusqlite::Connection::open(&path)?.execute_batch("CREATE TABLE prior(id INTEGER)")?;
    fs::write(dir.path().join("backups"), b"blocked").await?;

    assert!(Database::open(&path).await.is_err());

    let original = rusqlite::Connection::open(&path)?;
    assert!(original.table_exists(None, "prior")?);
    assert!(!original.table_exists(None, "_sqlx_migrations")?);
    Ok(())
}
