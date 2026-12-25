mod configuration;
mod logging;
mod metrics;
mod server;

use std::path::PathBuf;

use anyhow::{Context, Result};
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

    let mut registry = metrics::registry();
    let http_metrics = server::HttpMetrics::register(registry.sub_registry_with_prefix("http"));
    let metrics_routes = metrics::routes(registry);

    tokio::runtime::Runtime::new()
        .context("cannot start Tokio runtime")?
        .block_on(server::run(settings.server, http_metrics, metrics_routes))
}
