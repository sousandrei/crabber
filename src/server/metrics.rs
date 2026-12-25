#[cfg(test)]
mod tests;

use std::sync::Arc;

use axum::{
    Router,
    extract::{Request, State},
    http::{StatusCode, header},
    middleware::{Next, from_fn_with_state},
    response::{IntoResponse, Response},
    routing::get,
};
use prometheus_client::{
    encoding::{EncodeLabelSet, text::encode},
    metrics::{counter::Counter, family::Family},
    registry::Registry,
};

use super::matched_route;

#[derive(Clone, Debug, Hash, PartialEq, Eq, EncodeLabelSet)]
struct Endpoint {
    method: &'static str,
    route: String,
}

impl Endpoint {
    fn from_request(request: &Request) -> Self {
        let method = match request.method().as_str() {
            "GET" => "GET",
            "POST" => "POST",
            "PUT" => "PUT",
            "DELETE" => "DELETE",
            "HEAD" => "HEAD",
            "OPTIONS" => "OPTIONS",
            "PATCH" => "PATCH",
            "TRACE" => "TRACE",
            "CONNECT" => "CONNECT",
            _ => "OTHER",
        };

        Self {
            method,
            route: matched_route(request).to_owned(),
        }
    }
}

#[derive(Clone, Debug, Hash, PartialEq, Eq, EncodeLabelSet)]
struct Outcome {
    #[prometheus(flatten)]
    endpoint: Endpoint,
    status_code: u16,
}

#[derive(Default)]
struct HttpMetrics {
    requests: Family<Outcome, Counter>,
    timeouts: Family<Outcome, Counter>,
}

pub(super) fn instrument(app: Router) -> Router {
    let mut registry = Registry::with_prefix("crabber");
    let http = registry.sub_registry_with_prefix("http");
    let metrics = HttpMetrics::default();

    http.register(
        "requests",
        "HTTP requests by response status",
        metrics.requests.clone(),
    );
    http.register(
        "timeouts",
        "HTTP request and gateway timeouts",
        metrics.timeouts.clone(),
    );

    app.route("/metrics", get(scrape).with_state(Arc::new(registry)))
        .layer(from_fn_with_state(Arc::new(metrics), observe))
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

async fn observe(
    State(metrics): State<Arc<HttpMetrics>>,
    request: Request,
    next: Next,
) -> Response {
    let endpoint = Endpoint::from_request(&request);
    let response = next.run(request).await;

    let status = response.status();
    let outcome = Outcome {
        endpoint,
        status_code: status.as_u16(),
    };
    metrics.requests.get_or_create(&outcome).inc();

    if matches!(
        status,
        StatusCode::REQUEST_TIMEOUT | StatusCode::GATEWAY_TIMEOUT
    ) {
        metrics.timeouts.get_or_create(&outcome).inc();
    }

    response
}
