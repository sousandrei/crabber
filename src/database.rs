pub(crate) mod acquisition;
mod activity;
pub(crate) mod backup;
pub(crate) mod capacity;
mod catalog;
pub(crate) mod collections;
mod health;
mod indexers;
mod installation;
pub(crate) mod jobs;
mod library;
mod library_checks;
mod my_media;
mod narrow;
pub(crate) mod nzb;
pub(crate) mod publishing;
pub(crate) mod recovery;
mod removal;
pub(crate) mod retention;
mod selection;
mod sessions;
mod settings;
#[cfg(test)]
mod tests;
pub(crate) mod torrents;

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Context, Result};
use sqlx::{
    SqlitePool,
    migrate::{Migrate, Migrator},
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
};
use tokio::fs;

pub use catalog::CatalogError;
pub(crate) use settings::{DatabaseSettings, SharedSetting};

static MIGRATIONS: Migrator = sqlx::migrate!();

pub struct Database {
    pub(crate) storage: health::Storage,
    path: PathBuf,
    pool: SqlitePool,
    pub(crate) jobs_changed: std::sync::Arc<tokio::sync::Notify>,
    retention: std::sync::OnceLock<crate::configuration::Retention>,
    pub(crate) history: std::sync::OnceLock<crate::configuration::History>,
    pub(crate) retention_changes: tokio::sync::Mutex<()>,
    pub(crate) media_root: Option<PathBuf>,
    pub(crate) library: std::sync::OnceLock<crate::library::Library>,
}

impl Database {
    pub(crate) fn artwork_directory(&self) -> PathBuf {
        self.path.with_file_name("cache").join("artwork")
    }

    pub(crate) async fn open(path: &Path) -> Result<Self> {
        let directory = path.parent().context("missing database directory")?;
        fs::create_dir_all(directory).await?;
        let existing = fs::try_exists(path).await?;

        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(!existing)
            .foreign_keys(true);
        let pool = SqlitePoolOptions::new()
            .connect_with(options.clone())
            .await?;

        // Only bootstrap may create a file. Losing the mount must not start a new database.
        pool.set_connect_options(options.create_if_missing(false));

        if existing && pending(&pool).await? {
            backup::before_migration(path)
                .await
                .context("cannot back up database before migration")?;
        }

        let initialize_selection = existing && !sqlx::query_scalar!(
            r#"SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE name='wanted_media') AS "exists!: bool""#
        ).fetch_one(&pool).await?;
        MIGRATIONS
            .run(&pool)
            .await
            .context("cannot migrate database")?;
        if initialize_selection {
            sqlx::query!("INSERT OR IGNORE INTO wanted_media SELECT title_id FROM torrent_files WHERE title_id IS NOT NULL")
                .execute(&pool).await?;
        }
        Ok(Self {
            storage: health::Storage::default(),
            retention: std::sync::OnceLock::new(),
            history: std::sync::OnceLock::new(),
            retention_changes: tokio::sync::Mutex::new(()),
            media_root: None,
            library: std::sync::OnceLock::new(),
            jobs_changed: std::sync::Arc::default(),
            path: path.to_owned(),
            pool,
        })
    }

    async fn sqlite_available(&self) -> bool {
        let check = async {
            if !fs::metadata(&self.path)
                .await
                .is_ok_and(|file| file.is_file())
            {
                return false;
            }

            sqlx::query!("SELECT name FROM shared_settings LIMIT 1")
                .fetch_optional(&self.pool)
                .await
                .is_ok()
        };

        tokio::time::timeout(Duration::from_secs(2), check)
            .await
            .unwrap_or(false)
    }

    pub(crate) async fn close(&self) {
        self.pool.close().await;
    }
}

async fn pending(pool: &SqlitePool) -> Result<bool> {
    // Inspect an existing database without creating SQLx's history table before backup.
    let history: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = '_sqlx_migrations')"
    ).fetch_one(pool).await?;

    if !history {
        return Ok(true);
    }

    let applied = pool
        .acquire()
        .await?
        .list_applied_migrations("_sqlx_migrations")
        .await?;
    Ok(MIGRATIONS.iter().any(|migration| {
        migration.migration_type.is_up_migration()
            && !applied.iter().any(|row| row.version == migration.version)
    }))
}
