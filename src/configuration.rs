use std::{fs, path::Path};

use anyhow::{Context, Result};
use config::{Config, Environment, File, FileFormat};
use serde::{Deserialize, Deserializer, de};

use crate::{database::DatabaseSettings, logging::Logging, server::Server};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Settings {
    #[serde(default)]
    pub(crate) database: DatabaseSettings,
    #[serde(default)]
    pub(crate) server: Server,
    #[serde(default)]
    pub(crate) logging: Logging,
}

impl Settings {
    pub(crate) fn load(path: Option<&Path>) -> Result<Self> {
        Self::from_sources(path, Environment::default())
    }

    fn from_sources(path: Option<&Path>, environment: Environment) -> Result<Self> {
        let mut builder = Config::builder();

        if let Some(path) = path {
            builder = builder.add_source(Self::read_yaml(path)?);
        }

        let merged = builder
            .add_source(environment.prefix("CRABBER").separator("_"))
            .build()?;

        merged
            .try_deserialize()
            .context("invalid CRABBER_ environment settings")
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
            .try_deserialize::<Self>()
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
mod tests {
    use super::*;

    fn load(yaml: &str, vars: &[(&str, &str)]) -> Result<Settings> {
        let file = tempfile::NamedTempFile::new()?;
        fs::write(file.path(), yaml)?;

        let env = Environment::default().source(Some(
            vars.iter()
                .map(|&(key, value)| (key.to_owned(), value.to_owned()))
                .collect(),
        ));

        Settings::from_sources(Some(file.path()), env)
    }

    #[test]
    fn no_file_uses_defaults_but_an_explicit_file_is_required() -> Result<()> {
        let env = Environment::default().source(Some(config::Map::new()));
        let settings = Settings::from_sources(None, env.clone())?;

        assert_eq!(settings.server.host, "0.0.0.0");
        assert_eq!(settings.server.port, 2722);

        let dir = tempfile::tempdir()?;
        let missing = dir.path().join("missing.yml");
        assert!(Settings::from_sources(Some(&missing), env).is_err());

        Ok(())
    }

    #[test]
    fn validation_reports_the_field_without_echoing_its_value() {
        let Err(error) = load("{}", &[("CRABBER_LOGGING_FORMAT", "sensitive-value")]) else {
            panic!("invalid format was accepted");
        };

        let diagnostic = format!("{error:#}");

        assert!(diagnostic.contains("logging.format"));
        assert!(!diagnostic.contains("sensitive-value"));
    }

    #[test]
    fn overrides_are_per_field() -> Result<()> {
        let settings = load(
            "server:\n  host: localhost\n  port: 4000\nlogging:\n  format: json",
            &[
                ("CRABBER_SERVER_PORT", "8080"),
                ("OTHER_SERVER_HOST", "ignored"),
            ],
        )?;

        assert_eq!(settings.server.host, "localhost");
        assert_eq!(settings.server.port, 8080);

        Ok(())
    }

    #[test]
    fn rejects_bad_configuration_even_with_an_override() {
        for yaml in [
            "server: [",
            "other: {}",
            "server: {prt: 1}",
            "server: {host: 'http://example.org'}",
            "server: {port: 0}",
            "server: {port: 65536}",
            "server: {port: true}",
            "server: {port: 1.5}",
            "server: {host: true}",
            "logging: {level: 1}",
            "logging: {level: verbose}",
            "logging: {format: xml}",
        ] {
            assert!(
                load(yaml, &[("CRABBER_SERVER_PORT", "8080")]).is_err(),
                "{yaml}"
            );
        }
    }

    #[test]
    fn rejects_invalid_environment_settings() {
        for var in [
            ("CRABBER_SERVER_PORT", ""),
            ("CRABBER_SERVER_POT", "1"),
            ("CRABBER_LOGGING_LEVEL", "info,crabber=invalid"),
        ] {
            assert!(load("{}", &[var]).is_err(), "{var:?}");
        }
    }
}
