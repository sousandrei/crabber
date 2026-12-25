use serde::{Deserialize, Deserializer, de};
use tracing_subscriber::filter::{LevelFilter, Targets};

use crate::configuration::text;

#[derive(Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Format {
    #[default]
    Text,
    Json,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Color {
    #[default]
    Auto,
    Always,
    Never,
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Logging {
    #[serde(deserialize_with = "level")]
    pub(super) level: Targets,
    #[serde(deserialize_with = "format")]
    pub(super) format: Format,
    #[serde(deserialize_with = "color")]
    pub(super) color: Color,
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
