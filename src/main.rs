mod configuration;
mod logging;

use std::path::PathBuf;

use anyhow::Result;
use clap::Parser;
use configuration::Settings;

#[derive(Parser)]
#[command(version, about = "Crabber media service")]
struct Args {
    /// Read settings from this YAML file.
    #[arg(long, value_name = "PATH")]
    config: Option<PathBuf>,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let settings = Settings::load(args.config.as_deref())?;
    logging::init(settings.logging)?;
    tracing::info!(
        host = %settings.server.host,
        port = settings.server.port,
        "configuration loaded"
    );
    Ok(())
}
