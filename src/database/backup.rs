#[cfg(test)]
mod tests;

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Context, Result};
use rusqlite::{Connection, MAIN_DB, OpenFlags, backup::NO_PROGRESS};
use tempfile::NamedTempFile;
use time::{Date, OffsetDateTime, format_description::well_known::Iso8601};
use tokio::fs;

pub(super) async fn before_migration(source: &Path) -> Result<()> {
    let destination = timestamped(source, "migrations");
    snapshot(source, destination).await?;
    Ok(())
}

pub(crate) async fn manual(source: &Path) -> Result<PathBuf> {
    let destination = timestamped(source, "manual");
    snapshot(source, destination).await
}

fn timestamped(source: &Path, kind: &str) -> PathBuf {
    let now = OffsetDateTime::now_utc();
    source.with_file_name("backups").join(kind).join(format!(
        "{}-{}.db",
        now.date(),
        now.unix_timestamp_nanos()
    ))
}

pub(crate) async fn schedule(source: &Path) {
    loop {
        let today = OffsetDateTime::now_utc().date();
        if let Err(error) = daily(source, today).await {
            tracing::error!(%error, "daily database backup failed");
            tokio::time::sleep(Duration::from_secs(300)).await;
            continue;
        }

        let tomorrow = today.midnight().assume_utc() + time::Duration::DAY;
        let delay = (tomorrow - OffsetDateTime::now_utc())
            .try_into()
            .unwrap_or_default();
        tokio::time::sleep(delay).await;
    }
}

async fn daily(source: &Path, today: Date) -> Result<()> {
    let name = source.file_name().context("missing database name")?;
    let directory = source.with_file_name("backups").join("daily").join(name);
    let target = directory.join(format!("{today}.db"));

    if fs::try_exists(&target).await? {
        anyhow::ensure!(
            fs::metadata(&target).await?.is_file(),
            "invalid daily snapshot path"
        );
    } else {
        snapshot(source, target).await?;
    }

    prune(&directory, today).await
}

async fn prune(directory: &Path, today: Date) -> Result<()> {
    let mut files = fs::read_dir(directory).await?;
    while let Some(file) = files.next_entry().await? {
        let path = file.path();
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let Ok(date) = Date::parse(stem, &Iso8601::DATE) else {
            continue;
        };

        if (today - date).whole_days() >= 7
            && file.file_name() == format!("{date}.db").as_str()
            && file.file_type().await?.is_file()
        {
            fs::remove_file(path).await?;
        }
    }
    Ok(())
}

async fn snapshot(source: &Path, destination: PathBuf) -> Result<PathBuf> {
    let source = source.to_owned();

    tokio::task::spawn_blocking(move || {
        let connection = Connection::open_with_flags(source, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let directory = destination.parent().context("missing backup directory")?;
        std::fs::create_dir_all(directory)?;

        // Publish only complete snapshots, without replacing an earlier backup.
        let temporary = NamedTempFile::new_in(directory)?;
        connection.backup(MAIN_DB, temporary.path(), NO_PROGRESS)?;
        temporary.as_file().sync_all()?;
        temporary.persist_noclobber(&destination)?;

        Ok(destination)
    })
    .await
    .context("SQLite backup task failed")?
}
