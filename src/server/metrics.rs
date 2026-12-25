mod body;
mod measurements;
#[cfg(test)]
mod tests;

use std::{sync::Arc, time::Instant};

use axum::{
    Router,
    extract::{Request, State},
    http::StatusCode,
    middleware::{Next, from_fn_with_state},
    response::Response,
};
use prometheus_client::encoding::EncodeLabelSet;

use super::matched_route;
use body::{InFlight, measure};
pub(crate) use measurements::HttpMetrics;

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

pub(super) fn instrument(app: Router, metrics: HttpMetrics) -> Router {
    app.layer(from_fn_with_state(Arc::new(metrics), observe))
}

async fn observe(
    State(metrics): State<Arc<HttpMetrics>>,
    request: Request,
    next: Next,
) -> Response {
    let endpoint = Endpoint::from_request(&request);
    let active = InFlight::start(metrics.active_requests(&endpoint));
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
