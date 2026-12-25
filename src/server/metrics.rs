mod body;
mod measurements;
#[cfg(test)]
mod tests;

use std::{sync::Arc, time::Instant};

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
    registry::Registry,
};

use super::matched_route;
use body::{InFlight, measure};
use measurements::HttpMetrics;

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

pub(super) fn instrument(app: Router) -> Router {
    let mut registry = Registry::with_prefix("crabber");
    let metrics = HttpMetrics::register(registry.sub_registry_with_prefix("http"));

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
    let active = InFlight::start(metrics.in_flight.get_or_create_owned(&endpoint));
    let incoming = metrics.request_size.get_or_create_owned(&endpoint);
    let request = request.map(|body| measure(body, incoming, None));

    // Measure time to response headers, independent of a streaming body's lifetime.
    let started = Instant::now();
    let response = next.run(request).await;
    let elapsed = started.elapsed();

    let status = response.status();
    let outcome = Outcome {
        endpoint,
        status_code: status.as_u16(),
    };
    metrics.requests.get_or_create(&outcome).inc();
    metrics
        .duration
        .get_or_create(&outcome)
        .observe(elapsed.as_secs_f64());

    if matches!(
        status,
        StatusCode::REQUEST_TIMEOUT | StatusCode::GATEWAY_TIMEOUT
    ) {
        metrics.timeouts.get_or_create(&outcome).inc();
    }

    let outgoing = metrics.response_size.get_or_create_owned(&outcome);
    response.map(|body| measure(body, outgoing, Some(active)))
}
