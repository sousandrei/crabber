mod access;
mod discovery;
mod download;
mod reference;
mod selection;
pub(crate) mod setup;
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

fn services(shutdown: watch::Receiver<()>) -> connectrpc::Router {
    let system = system::System {
        started: Instant::now(),
        samples: system::Sampler::default(),
        shutdown: shutdown.clone(),
    };
    connectrpc::Router::new()
        .add_service(Arc::new(system))
        .add_service(Arc::new(access::Service))
        .add_service(Arc::new(setup::Service))
        .add_service(Arc::new(selection::Service))
        .add_service(Arc::new(discovery::Service))
        .add_service(Arc::new(download::Service { shutdown }))
}

pub(crate) fn routes(shutdown: watch::Receiver<()>) -> Router {
    // Keep Axum's matched routes available to tracing and HTTP metrics.
    let rpc = services(shutdown);
    let paths: Vec<_> = rpc.methods().map(|name| format!("/{name}")).collect();
    let service = rpc.into_axum_service();
    paths.into_iter().fold(reference::routes(), |app, path| {
        app.route_service(&path, service.clone())
    })
}

#[cfg(test)]
mod tests;
