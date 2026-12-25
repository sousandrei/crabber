mod system;

use std::sync::Arc;

use axum::Router;
use tokio::{sync::watch, time::Instant};

// Buf owns both module trees. Regeneration would overwrite formatting and lint fixes.
#[rustfmt::skip]
#[allow(clippy::all, clippy::pedantic)]
#[path = "../generated/messages/mod.rs"]
pub mod messages;

#[rustfmt::skip]
#[allow(clippy::all, clippy::pedantic)]
#[path = "../generated/services/mod.rs"]
pub mod services;

pub(crate) fn routes(shutdown: watch::Receiver<()>) -> Router {
    let system = system::System {
        started: Instant::now(),
        shutdown,
    };
    let rpc = connectrpc::Router::new().add_service(Arc::new(system));

    // Keep Axum's matched routes available to tracing and HTTP metrics.
    let paths: Vec<_> = rpc.methods().map(|name| format!("/{name}")).collect();
    let service = rpc.into_axum_service();
    paths.into_iter().fold(Router::new(), |app, path| {
        app.route_service(&path, service.clone())
    })
}

#[cfg(test)]
mod tests;
