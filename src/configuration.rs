use std::{fs, net::IpAddr, num::NonZeroU16, path::Path};

use anyhow::{Context, Result, ensure};
use config::{Config, Environment, File, FileFormat};
use serde::{Deserialize, Deserializer, de};

use crate::logging::Logging;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Settings {
    #[serde(default)]
    pub server: Server,
    #[serde(default)]
    pub logging: Logging,
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Server {
    #[serde(deserialize_with = "text")]
    pub host: String,
    #[serde(deserialize_with = "port")]
    pub port: u16,
}

impl Default for Server {
    fn default() -> Self {
        Self {
            host: "0.0.0.0".into(),
            port: 2722,
        }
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

fn port<'de, D: Deserializer<'de>>(input: D) -> Result<u16, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Port {
        Number(NonZeroU16),
        Text(String),
    }
    let invalid = || de::Error::custom("server.port must be an integer from 1 to 65535");
    let value = match Port::deserialize(input).map_err(|_| invalid())? {
        Port::Number(value) => value,
        Port::Text(value) => value.parse().map_err(|_| invalid())?,
    };
    Ok(value.get())
}

fn valid_host(host: &str) -> bool {
    if host.parse::<IpAddr>().is_ok() {
        return true;
    }
    let name = host.strip_suffix('.').unwrap_or(host);
    name.len() <= 253
        && name.bytes().any(|b| b.is_ascii_alphabetic())
        && name.split('.').all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

impl Settings {
    pub fn load(path: Option<&Path>) -> Result<Self> {
        Self::from_sources(path, Environment::default())
    }

    fn from_sources(path: Option<&Path>, environment: Environment) -> Result<Self> {
        let mut builder = Config::builder();
        if let Some(path) = path {
            let yaml = fs::read_to_string(path)
                .with_context(|| format!("cannot read configuration file {}", path.display()))?;
            let file = Config::builder()
                .add_source(File::from_str(&yaml, FileFormat::Yaml))
                .build()
                .with_context(|| format!("invalid YAML in {}", path.display()))?;
            // Validate the explicit file even when an override would mask a mistake.
            Self::validate(file.clone())
                .with_context(|| format!("invalid configuration in {}", path.display()))?;
            builder = builder.add_source(file);
        }
        let merged = builder
            .add_source(environment.prefix("CRABBER").separator("_"))
            .build()?;
        Self::validate(merged).context("invalid CRABBER_ environment settings")
    }

    fn validate(config: Config) -> Result<Self> {
        let settings: Self = config.try_deserialize()?;
        ensure!(
            valid_host(&settings.server.host),
            "server.host must be an IP address or hostname"
        );
        Ok(settings)
    }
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
