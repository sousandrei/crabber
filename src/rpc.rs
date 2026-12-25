mod system;

use std::sync::Arc;

use axum::Router;
use tokio::{sync::watch, time::Instant};

// Buf owns this file and recreates it after formatting. It is absent before the first build.
#[rustfmt::skip]
#[expect(
    clippy::cast_lossless,
    clippy::elidable_lifetime_names,
    clippy::missing_fields_in_debug,
    clippy::pub_underscore_fields,
    clippy::semicolon_if_nothing_returned,
    clippy::single_match_else,
    reason = "Buffa emits these patterns in its generated message views"
)]
#[path = "../generated/messages/mod.rs"]
pub mod messages;

// Buf also regenerates the service module, which is absent before the first build.
#[rustfmt::skip]
#[expect(
    clippy::doc_markdown,
    reason = "Connect generates doc comments with unquoted identifiers"
)]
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
