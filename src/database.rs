mod backup;
mod settings;
#[cfg(test)]
mod tests;

use std::{path::Path, time::SystemTime};

use anyhow::{Context, Result};
use sqlx::{
    SqlitePool,
    migrate::{Migrate, Migrator},
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
};
use tokio::fs;

pub(crate) use settings::{DatabaseSettings, SharedSetting};

static MIGRATIONS: Migrator = sqlx::migrate!();

pub(crate) struct Database {
    pool: SqlitePool,
}

impl Database {
    pub(crate) async fn open(path: &Path) -> Result<Self> {
        let directory = path.parent().context("missing database directory")?;
        fs::create_dir_all(directory).await?;
        let existing = fs::try_exists(path).await?;

        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(!existing)
            .foreign_keys(true);
        let pool = SqlitePoolOptions::new().connect_with(options).await?;

        if existing && pending(&pool).await? {
            let stamp = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)?
                .as_nanos();
            let target = directory
                .join("backups/migrations")
                .join(format!("{stamp}.db"));
            backup::snapshot(path, target)
                .await
                .context("cannot back up database before migration")?;
        }

        MIGRATIONS
            .run(&pool)
            .await
            .context("cannot migrate database")?;
        Ok(Self { pool })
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
