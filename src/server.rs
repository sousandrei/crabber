mod health;
mod metrics;
mod settings;
mod shutdown;

use std::time::Duration;

use anyhow::{Context, Result};
use axum::{
    Router,
    extract::{MatchedPath, Request},
    response::Response,
};
use tokio::{net::TcpListener, sync::oneshot};
use tower::ServiceBuilder;
use tower_http::{
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    trace::TraceLayer,
};
use tracing::Span;

use crate::database::Database;
use health::Readiness;
pub(crate) use metrics::HttpMetrics;
pub(crate) use settings::Server;

pub(crate) struct Services {
    pub discovery: crate::discovery::Discovery,
    pub acquisition: std::sync::Arc<crate::acquisition::Manager>,
    pub setup: std::sync::Arc<crate::rpc::setup::State>,
}

pub(crate) async fn run(
    settings: Server,
    http_metrics: HttpMetrics,
    routes: Router,
    Services {
        discovery,
        acquisition,
        setup,
    }: Services,
    database: std::sync::Arc<Database>,
    scheduler: crate::scheduler::Scheduler,
) -> Result<bool> {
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

    let readiness = Readiness::default();
    let (stop_streams, shutdown_streams) = tokio::sync::watch::channel(());
    let mut rpc = crate::rpc::routes(shutdown_streams);
    if let Some(manager) = acquisition.usenet.clone() {
        rpc = rpc.layer(axum::Extension(manager));
    }
    if let Some(manager) = acquisition.torrents.clone() {
        rpc = rpc.layer(axum::Extension(manager));
    }

    let rpc = rpc
        .layer(axum::Extension(acquisition))
        .layer(axum::middleware::from_fn_with_state(
            database.clone(),
            crate::library::authorize,
        ))
        .layer(axum::Extension(database.clone()))
        .layer(axum::Extension(setup.clone()));
    let app = router(
        routes
            .merge(health::routes(readiness.clone(), database.clone()))
            .route(
                "/signin-background",
                axum::routing::get(crate::discovery::artwork::sign_in_background),
            )
            .merge(rpc)
            .layer(axum::Extension(discovery)),
        http_metrics,
    );
    let signal = shutdown::signal().context("cannot register shutdown handlers")?;

    let (stop, stopping) = oneshot::channel();
    let server = axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            let _ = stopping.await;
        })
        .into_future();
    tokio::pin!(server);
    let (stop_jobs, stopping_jobs) = oneshot::channel();
    let jobs = scheduler.run(stopping_jobs);
    tokio::pin!(jobs);

    readiness.set(true);
    tracing::info!(%address, "HTTP server listening");

    let reload = tokio::select! {
        result = &mut server => return result.map(|()|false).context("HTTP server failed"),
        () = &mut jobs => anyhow::bail!("job scheduler stopped unexpectedly"),
        () = crate::library::listen(&database) => anyhow::bail!("library listener stopped unexpectedly"),
        () = signal => false,
        () = setup.reload.notified()=>true,
    };

    tracing::info!(reload, "draining requests and background jobs");
    shutdown::drain(&readiness, stop, async {
        let _ = stop_streams.send(());
        let _ = stop_jobs.send(());
        let (result, ()) = tokio::join!(server, jobs);
        database.close().await;
        result
    })
    .await?;
    Ok(reload)
}

fn router(app: Router, http_metrics: HttpMetrics) -> Router {
    let trace = TraceLayer::new_for_http()
        .make_span_with(request_span)
        .on_request(())
        .on_response(|response: &Response, elapsed: Duration, _: &Span| {
            let status_code = response.status().as_u16();
            let latency_ms = elapsed.as_secs_f64() * 1000.0;
            if response.status().is_server_error() {
                tracing::error!(status_code, latency_ms, "HTTP request failed");
            } else if response.status().is_client_error() {
                tracing::warn!(status_code, latency_ms, "HTTP request rejected");
            } else if elapsed >= Duration::from_secs(5) {
                tracing::info!(status_code, latency_ms, "slow HTTP response");
            } else {
                tracing::debug!(status_code, latency_ms, "HTTP response");
            }
        });

    let middleware = ServiceBuilder::new()
        // Generate our own correlation ID so client input never becomes a log field.
        .map_request(|mut request: Request| {
            request.headers_mut().remove("x-request-id");
            request
        })
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
        .layer(trace)
        .layer(PropagateRequestIdLayer::x_request_id());

    metrics::instrument(app, http_metrics).layer(middleware)
}

fn request_span(request: &Request) -> Span {
    let request_id = request
        .headers()
        .get("x-request-id")
        .and_then(|id| id.to_str().ok());

    // Raw paths and query strings can contain credentials.
    let route = matched_route(request);

    tracing::info_span!("http_request", request_id, method = %request.method(), route)
}

fn matched_route(request: &Request) -> &str {
    request
        .extensions()
        .get::<MatchedPath>()
        .map_or("unmatched", MatchedPath::as_str)
}
