use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use rusqlite::{Connection, MAIN_DB, OpenFlags, backup::NO_PROGRESS};
use tempfile::NamedTempFile;

pub(super) async fn snapshot(source: &Path, destination: PathBuf) -> Result<PathBuf> {
    let source = source.to_owned();

    tokio::task::spawn_blocking(move || {
        let directory = destination.parent().context("missing backup directory")?;
        std::fs::create_dir_all(directory)?;

        // Publish only complete snapshots, without replacing an earlier backup.
        let temporary = NamedTempFile::new_in(directory)?;
        let connection = Connection::open_with_flags(source, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        connection.backup(MAIN_DB, temporary.path(), NO_PROGRESS)?;
        temporary.as_file().sync_all()?;
        temporary.persist_noclobber(&destination)?;

        Ok(destination)
    })
    .await
    .context("SQLite backup task failed")?
}
