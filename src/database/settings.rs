use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::Deserialize;

use super::Database;

pub(crate) struct SharedSetting {
    pub(crate) name: String,
    pub(crate) value: String,
}

impl Database {
    pub(crate) async fn shared_settings(&self) -> Result<Vec<SharedSetting>> {
        sqlx::query_as!(SharedSetting, "SELECT name, value FROM shared_settings")
            .fetch_all(&self.pool)
            .await
            .context("cannot read shared settings")
    }
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct DatabaseSettings {
    #[serde(deserialize_with = "path")]
    path: Option<PathBuf>,
}

fn path<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Option<PathBuf>, D::Error> {
    let value = crate::configuration::text(input)?;
    let path = PathBuf::from(&value);

    if value.trim().is_empty() || path.file_name().is_none() || value == ":memory:" {
        return Err(serde::de::Error::custom("expected a database file path"));
    }

    Ok(Some(path))
}

impl DatabaseSettings {
    pub(crate) fn resolve(self) -> Result<PathBuf> {
        let path = match self.path {
            Some(path) => path,
            None => dirs::data_local_dir()
                .context("cannot locate the application data directory, set CRABBER_DATABASE_PATH")?
                .join("crabber")
                .join("crabber.db"),
        };

        Ok(std::path::absolute(path)?)
    }
}
