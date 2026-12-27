#[cfg(all(feature = "dev-auth", not(debug_assertions)))]
compile_error!("dev-auth is only available in debug builds");

pub mod acquisition;
mod configuration;
mod database;
pub mod discovery;
pub mod indexers;
#[cfg(test)]
mod jellyfin_test;
mod library;
mod logging;
pub mod media;
mod metrics;
pub mod providers;
mod rpc;
pub mod scheduler;
mod secret;
mod server;
pub mod torrents;
pub mod usenet;

use std::{path::PathBuf, sync::Arc};

use anyhow::{Context, Result};
use clap::Parser;
use configuration::Deployment;
pub use database::{CatalogError, Database};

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
    let result = runtime.block_on(async {
        match args.command {
            Some(Command::Backup) => {
                let path = database::backup::manual(&deployment.path).await?;
                println!("{}", path.display());
                Ok(())
            }
            None => run(deployment).await,
        }
    });
    // A blocking snapshot may still be running after the shared shutdown deadline.
    runtime.shutdown_background();
    result
}

async fn run(deployment: Deployment) -> Result<()> {
    let mut first = true;
    while serve(deployment.clone(), first).await? {
        first = false;
    }
    Ok(())
}

async fn serve(deployment: Deployment, first: bool) -> Result<bool> {
    let mut database = Database::open(&deployment.path).await.with_context(|| {
        format!(
            "cannot initialize database at {}",
            deployment.path.display()
        )
    })?;

    let path = deployment.path.clone();
    let mut registry = metrics::registry();
    let outbound = crabber_http::Metrics::register(&mut registry);
    let (setup, mut settings) =
        rpc::setup::State::load(&database, deployment, outbound.clone()).await?;
    if first {
        logging::init(settings.logging)?;
        #[cfg(feature = "dev-auth")]
        tracing::warn!(
            "Development authentication enabled. Local test accounts can modify shared selections"
        );
    }
    let http_metrics = server::HttpMetrics::register(registry.sub_registry_with_prefix("http"));
    let job_metrics =
        scheduler::SchedulerMetrics::register(registry.sub_registry_with_prefix("scheduler"));
    let torrent_root = settings
        .qbittorrent
        .as_ref()
        .and(settings.indexers.media.as_ref())
        .map(PathBuf::from);
    let nzb_root = settings
        .sabnzbd
        .as_ref()
        .map(|client| client.complete.clone());
    database.storage.configure(
        torrent_root
            .into_iter()
            .map(|path| ("qBittorrent", path))
            .chain(nzb_root.map(|path| ("SABnzbd", path))),
    );
    if !database.available().await {
        tracing::error!("Database or media storage unavailable, pausing normal work");
    }

    let database = Arc::new(database);
    let mut scheduler = scheduler::Scheduler::new(database.clone(), job_metrics);
    library::Library::register(
        &database,
        settings.jellyfin,
        settings.sabnzbd.as_ref().map(|s| s.complete.clone()),
        &outbound,
        &mut scheduler,
    )
    .await?;
    let mapping = settings.qbittorrent.as_mut().and_then(|q| q.paths.take());
    let client = settings
        .qbittorrent
        .map(|config| config.client(&outbound))
        .transpose()?;
    let torrents =
        torrents::Manager::register(database.clone(), client, &mut scheduler, mapping).await?;

    let usenet = usenet::Manager::register(
        database.clone(),
        settings.sabnzbd,
        &outbound,
        &mut scheduler,
    )
    .await?;

    database.history.get_or_init(|| settings.history);
    database.initialize_retention(settings.retention).await?;
    let acquisition = acquisition::Manager::register(
        database.clone(),
        settings.indexers,
        &outbound,
        &mut scheduler,
        torrents.clone(),
        usenet.clone(),
    )
    .await?;

    let discovery = discovery::Discovery::register(
        database.clone(),
        &mut scheduler,
        &outbound,
        settings.tmdb.key,
    )?;
    discovery.set_adult_enabled(settings.adult);
    let metrics_routes = metrics::routes(registry);
    database::backup::register(&mut scheduler, path).await?;

    server::run(
        settings.server,
        http_metrics,
        metrics_routes,
        server::Services {
            discovery,
            acquisition,
            setup,
        },
        database,
        scheduler,
    )
    .await
}
