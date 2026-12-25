use std::sync::Arc;

use axum::{
    Router,
    extract::State,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use prometheus_client::{encoding::text::encode, registry::Registry};

pub(crate) fn registry() -> Registry {
    Registry::with_prefix("crabber")
}

// Registration ends here. Modules keep their own handles for recording measurements.
pub(crate) fn routes(registry: Registry) -> Router {
    Router::new()
        .route("/metrics", get(scrape))
        .with_state(Arc::new(registry))
}

async fn scrape(State(registry): State<Arc<Registry>>) -> Result<Response, StatusCode> {
    let mut body = String::new();
    encode(&mut body, &registry).map_err(|error| {
        tracing::error!(%error, "cannot encode metrics");
        StatusCode::INTERNAL_SERVER_ERROR
    })?;

    let content_type = "application/openmetrics-text; version=1.0.0; charset=utf-8";
    Ok(([(header::CONTENT_TYPE, content_type)], body).into_response())
}
