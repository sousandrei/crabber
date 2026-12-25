mod configuration;
mod database;
mod logging;
mod metrics;
mod server;

use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Parser;
use configuration::Deployment;
use database::Database;

#[derive(Parser)]
#[command(version, about = "Crabber media service")]
struct Args {
    /// Read settings from this YAML file.
    #[arg(long, value_name = "PATH")]
    config: Option<PathBuf>,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let deployment = Deployment::load(args.config.as_deref())?;

    tokio::runtime::Runtime::new()
        .context("cannot start Tokio runtime")?
        .block_on(run(deployment))
}

async fn run(deployment: Deployment) -> Result<()> {
    let database = Database::open(&deployment.path).await.with_context(|| {
        format!(
            "cannot initialize database at {}",
            deployment.path.display()
        )
    })?;

    let settings = deployment.resolve(database.shared_settings().await?)?;
    logging::init(settings.logging)?;

    let mut registry = metrics::registry();
    let http_metrics = server::HttpMetrics::register(registry.sub_registry_with_prefix("http"));
    let metrics_routes = metrics::routes(registry);

    server::run(
        settings.server,
        http_metrics,
        metrics_routes,
        database.close(),
    )
    .await
}
