mod settings;

use std::io::{self, IsTerminal};

use anyhow::{Context, Result};
use tracing::Subscriber;
use tracing_subscriber::{
    fmt::{self, MakeWriter, time::UtcTime},
    prelude::*,
};

pub(crate) use settings::Logging;
use settings::{Color, Format};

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
