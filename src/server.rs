use anyhow::{Context, Result};
use axum::Router;
use tokio::net::TcpListener;

use crate::configuration::Server;

pub(crate) async fn run(settings: Server) -> Result<()> {
    let listener = TcpListener::bind((settings.host.as_str(), settings.port))
        .await
        .with_context(|| {
            format!(
                "cannot bind HTTP server to {}:{}",
                settings.host, settings.port
            )
        })?;
    let address = listener
        .local_addr()
        .context("cannot read HTTP listener address")?;
    tracing::info!(%address, "HTTP server listening");
    axum::serve(listener, Router::new())
        .await
        .context("HTTP server failed")
}
