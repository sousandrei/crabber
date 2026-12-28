use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use config::{Config, Environment, File, FileFormat, Source};
use serde::{Deserialize, Deserializer, de};

use crate::{
    database::{DatabaseSettings, SharedSetting},
    logging::Logging,
    server::Server,
};

#[derive(Clone)]
pub(crate) struct Deployment {
    pub(crate) path: PathBuf,
    overrides: Config,
    environment_keys: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Settings {
    #[serde(default)]
    pub(crate) retention: Retention,
    #[serde(default)]
    pub(crate) history: History,
    #[serde(default)]
    pub(crate) adult: bool,
    #[serde(default)]
    database: DatabaseSettings,
    #[serde(default)]
    pub(crate) server: Server,
    #[serde(default)]
    pub(crate) logging: Logging,
    #[serde(default)]
    pub(crate) tmdb: TmdbSettings,
    #[serde(default)]
    pub(crate) indexers: crate::indexers::Settings,
    pub(crate) jellyfin: Option<crate::library::Settings>,
    pub(crate) sabnzbd: Option<crate::usenet::Settings>,
    pub(crate) qbittorrent: Option<crate::torrents::Settings>,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum History {
    #[default]
    Anyone,
    Requester,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Retention {
    #[default]
    KeepEverything,
    Balanced,
    SaveSpace,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TmdbSettings {
    #[serde(default, deserialize_with = "tmdb_key")]
    pub(crate) key: Option<tmdb::ApiKey>,
}

fn tmdb_key<'de, D: Deserializer<'de>>(input: D) -> Result<Option<tmdb::ApiKey>, D::Error> {
    tmdb::ApiKey::parse(text(input)?)
        .map(Some)
        .ok_or_else(|| de::Error::custom("expected a TMDB v3 API key"))
}

impl Deployment {
    pub(crate) fn managed_by(&self, key: &str) -> Option<&'static str> {
        if self.environment_keys.iter().any(|name| {
            name == key
                || name
                    .strip_prefix(key)
                    .is_some_and(|suffix| suffix.starts_with('.'))
        }) {
            Some("environment")
        } else {
            self.locked(key).then_some("YAML")
        }
    }

    pub(crate) fn locked(&self, key: &str) -> bool {
        self.overrides.get::<config::Value>(key).is_ok()
    }

    pub(crate) fn load(path: Option<&Path>) -> Result<Self> {
        Self::from_sources(path, Environment::default())
    }

    pub(crate) fn from_sources(path: Option<&Path>, environment: Environment) -> Result<Self> {
        let mut builder = Config::builder();

        if let Some(path) = path {
            builder = builder.add_source(Self::read_yaml(path)?);
        }

        let environment = environment.prefix("CRABBER").separator("_");
        let environment_keys = environment.collect()?.into_keys().collect();
        let merged = builder.add_source(environment).build()?;

        let bootstrap: Settings = merged
            .clone()
            .try_deserialize()
            .context("invalid CRABBER_ environment settings")?;

        Ok(Self {
            path: bootstrap.database.resolve()?,
            overrides: merged,
            environment_keys,
        })
    }

    pub(crate) fn resolve(&self, saved: Vec<SharedSetting>) -> Result<Settings> {
        self.effective(saved, &serde_json::json!({}))
    }

    pub(crate) fn effective(
        &self,
        saved: Vec<SharedSetting>,
        ui: &serde_json::Value,
    ) -> Result<Settings> {
        let mut builder = Config::builder().add_source(Config::try_from(ui)?);
        for setting in saved {
            // Older installations could persist share limits. qBittorrent now owns them.
            if matches!(
                setting.name.as_str(),
                "qbittorrent.seeding.ratio"
                    | "qbittorrent.seeding.minutes"
                    | "qbittorrent.seeding.inactive"
            ) {
                continue;
            }

            // Only shared, non-secret fields belong here. The DB cannot redirect itself.
            anyhow::ensure!(
                matches!(
                    setting.name.as_str(),
                    "jellyfin.url"
                        | "jellyfin.public_url"
                        | "server.host"
                        | "server.port"
                        | "logging.level"
                        | "logging.format"
                        | "logging.color"
                ),
                "unsupported shared setting in database"
            );
            builder = builder.set_default(setting.name, setting.value)?;
        }

        builder
            .add_source(self.overrides.clone())
            .build()?
            .try_deserialize()
            .context("invalid shared settings in database")
    }

    fn read_yaml(path: &Path) -> Result<Config> {
        let yaml = fs::read_to_string(path)
            .with_context(|| format!("cannot read configuration file {}", path.display()))?;

        let file = Config::builder()
            .add_source(File::from_str(&yaml, FileFormat::Yaml))
            .build()
            .with_context(|| format!("invalid YAML in {}", path.display()))?;

        // Validate the explicit file even when an override would mask a mistake.
        file.clone()
            .try_deserialize::<Settings>()
            .with_context(|| format!("invalid configuration in {}", path.display()))?;

        Ok(file)
    }
}

// Untagged decoding checks the original YAML type before config can coerce it.
pub(crate) fn text<'de, D: Deserializer<'de>>(input: D) -> Result<String, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Text {
        String(String),
    }

    let Text::String(value) =
        Text::deserialize(input).map_err(|_| de::Error::custom("expected a string"))?;

    Ok(value)
}

#[cfg(test)]
mod tests;
