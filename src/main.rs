mod configuration;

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
    println!(
        "Configuration loaded for {} on port {}",
        settings.server.host, settings.server.port
    );
    Ok(())
}
