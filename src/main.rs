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
    #[arg(long, global = true, value_name = "PATH")]
    config: Option<PathBuf>,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(clap::Subcommand)]
enum Command {
    /// Back up the existing database without starting the server or migrating it.
    Backup,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let deployment = Deployment::load(args.config.as_deref())?;

    let runtime = tokio::runtime::Runtime::new().context("cannot start Tokio runtime")?;
    runtime.block_on(async {
        match args.command {
            Some(Command::Backup) => {
                let path = database::backup::manual(&deployment.path).await?;
                println!("{}", path.display());
                Ok(())
            }
            None => run(deployment).await,
        }
    })
}

async fn run(deployment: Deployment) -> Result<()> {
    let database = Database::open(&deployment.path).await.with_context(|| {
        format!(
            "cannot initialize database at {}",
            deployment.path.display()
        )
    })?;

    let path = deployment.path.clone();
    let settings = deployment.resolve(database.shared_settings().await?)?;
    logging::init(settings.logging)?;

    let mut registry = metrics::registry();
    let http_metrics = server::HttpMetrics::register(registry.sub_registry_with_prefix("http"));
    let metrics_routes = metrics::routes(registry);

    let server = server::run(
        settings.server,
        http_metrics,
        metrics_routes,
        database.close(),
    );

    tokio::select! {
        result = server => result,
        () = database::backup::schedule(&path) => anyhow::bail!("backup scheduler stopped"),
    }
}
