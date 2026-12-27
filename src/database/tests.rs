use super::*;

#[tokio::test]
async fn removal_scope_follows_owned_files_across_seasons_and_skips_extras() -> Result<()> {
    use crate::media::MediaId;

    let dir = tempfile::tempdir()?;
    let path = dir.path().join("crabber.db");
    let db = Database::open(&path).await?;
    let [pilot, second, premiere, finale, single] = std::array::from_fn(|_| MediaId::generate());

    {
        let conn = rusqlite::Connection::open(&path)?;
        for id in [pilot, second, premiere, finale, single] {
            conn.execute(
                "INSERT INTO titles VALUES (?,'episode','general',0)",
                [id.to_string()],
            )?;
        }
        conn.execute_batch(
            "INSERT INTO torrent_jobs VALUES (lower(hex(zeroblob(20))),'pack','managed','tmp','media');
             INSERT INTO nzb_jobs(id,state) VALUES ('series','complete'),('single','complete');"
        )?;
        for (index, title) in (0_i32..).zip([Some(pilot), Some(second), None]) {
            conn.execute(
                "INSERT INTO torrent_files(hash,file_index,path,bytes,title_id)
                          VALUES (lower(hex(zeroblob(20))),?, 'file', 10,?)",
                (index, title.map(|id| id.to_string())),
            )?;
        }
        for (job, id, season) in [
            ("series", premiere, 1),
            ("series", finale, 2),
            ("single", single, 2),
        ] {
            conn.execute(
                "INSERT INTO nzb_titles(job_id,title_id,season,episode) VALUES (?,?,?,1)",
                (job, id.to_string(), season),
            )?;
        }
    }

    for (id, expected, torrent) in [
        (second, vec![pilot, second], true),
        (premiere, vec![premiere, finale], false),
        (single, vec![single], false),
    ] {
        let scope = db.download_scope(id).await?.unwrap();
        let mut titles = expected
            .into_iter()
            .map(|key| key.to_string())
            .collect::<Vec<_>>();
        titles.sort();
        assert_eq!(scope.titles, titles);
        assert_eq!(scope.torrent, torrent);
    }

    assert!(db.begin_removal("pack", &[pilot], None).await?.is_none());
    assert!(!db.remove_nzb("series", &[finale], None).await?);
    Ok(())
}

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
