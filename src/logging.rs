use std::io::{self, IsTerminal};

use crate::configuration::text;
use anyhow::{Context, Result};
use serde::{Deserialize, Deserializer, de};
use tracing::Subscriber;
use tracing_subscriber::{
    filter::{LevelFilter, Targets},
    fmt::{self, MakeWriter, time::UtcTime},
    prelude::*,
};

#[derive(Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Format {
    #[default]
    Text,
    Json,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Color {
    #[default]
    Auto,
    Always,
    Never,
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Logging {
    #[serde(deserialize_with = "level")]
    level: Targets,
    #[serde(deserialize_with = "format")]
    format: Format,
    #[serde(deserialize_with = "color")]
    color: Color,
}

fn format<'de, D: Deserializer<'de>>(input: D) -> Result<Format, D::Error> {
    Format::deserialize(input).map_err(|_| de::Error::custom("logging.format must be text or json"))
}

fn color<'de, D: Deserializer<'de>>(input: D) -> Result<Color, D::Error> {
    Color::deserialize(input)
        .map_err(|_| de::Error::custom("logging.color must be auto, always or never"))
}

impl Default for Logging {
    fn default() -> Self {
        Self {
            level: Targets::new().with_default(LevelFilter::INFO),
            format: Format::Text,
            color: Color::Auto,
        }
    }
}

// A misspelled level must not silently become a target name.
fn level<'de, D: Deserializer<'de>>(input: D) -> Result<Targets, D::Error> {
    let value = text(input)?;
    let mut filter = Targets::new();
    for directive in value.split(',').map(str::trim) {
        let (target, level) = directive
            .split_once('=')
            .map_or((None, directive), |(t, l)| (Some(t), l));
        if level.is_empty()
            || target.is_some_and(|t| t.is_empty() || t.contains(char::is_whitespace))
        {
            return Err(de::Error::custom("expected a log level or module=level"));
        }
        let level = level.parse::<LevelFilter>().map_err(|_| {
            de::Error::custom("logging.level requires off, error, warn, info, debug or trace")
        })?;
        filter = match target {
            Some(target) => filter.with_target(target, level),
            None => filter.with_default(level),
        };
    }
    Ok(filter)
}

pub(crate) fn init(settings: Logging) -> Result<()> {
    subscriber(settings, io::stdout, io::stdout().is_terminal())
        .try_init()
        .context("cannot initialize logging")
}

fn subscriber<W>(settings: Logging, writer: W, terminal: bool) -> impl Subscriber + Send + Sync
where
    W: for<'a> MakeWriter<'a> + Send + Sync + 'static,
{
    let output = fmt::layer()
        .with_writer(writer)
        .with_timer(UtcTime::rfc_3339());
    let layer = match settings.format {
        Format::Json => output.json().with_ansi(false).boxed(),
        Format::Text => output
            .with_ansi(match settings.color {
                Color::Auto => terminal,
                Color::Always => true,
                Color::Never => false,
            })
            .boxed(),
    };
    tracing_subscriber::registry()
        .with(settings.level)
        .with(layer)
}

#[cfg(test)]
mod tests {
    use std::{
        io::{Read, Seek},
        sync::Mutex,
    };

    use super::*;

    fn capture(settings: Logging, terminal: bool) -> Result<String> {
        let mut file = tempfile::tempfile()?;
        let writer = Mutex::new(file.try_clone()?);
        tracing::subscriber::with_default(subscriber(settings, writer, terminal), || {
            tracing::info!("startup");
            tracing::debug!(target: "crabber::indexer", count = 3, "results");
        });
        file.rewind()?;
        let mut output = String::new();
        file.read_to_string(&mut output)?;
        Ok(output)
    }

    #[test]
    fn default_text_color_follows_the_terminal() -> Result<()> {
        for terminal in [true, false] {
            let output = capture(Logging::default(), terminal)?;
            assert!(output.contains("startup"));
            assert!(!output.contains("results"));
            assert_eq!(output.contains('\x1b'), terminal);
        }
        Ok(())
    }

    #[test]
    fn json_is_one_line_per_event_with_target_filtering() -> Result<()> {
        let settings: Logging = serde_json::from_str(
            r#"{"level":"warn,crabber::indexer=debug","format":"json","color":"always"}"#,
        )?;
        let output = capture(settings, true)?;
        assert_eq!(output.lines().count(), 1);
        assert!(!output.contains('\x1b'));
        let record: serde_json::Value = serde_json::from_str(&output)?;
        assert_eq!(record["level"], "DEBUG");
        assert_eq!(record["fields"]["count"], 3);
        assert!(record["timestamp"].as_str().unwrap().ends_with('Z'));
        Ok(())
    }
}
