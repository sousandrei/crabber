use axum::http::StatusCode;
use prometheus_client::{
    metrics::{counter::Counter, family::Family, gauge::Gauge, histogram::Histogram},
    registry::Registry,
};

use super::{Endpoint, Outcome};

const SECONDS: [f64; 13] = [
    0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0, 30.0,
];
const BYTES: [f64; 10] = [
    256.,
    1024.,
    4096.,
    16_384.,
    65_536.,
    262_144.,
    1_048_576.,
    4_194_304.,
    16_777_216.,
    67_108_864.,
];

pub(crate) struct HttpMetrics {
    pub(super) requests: Family<Outcome, Counter>,
    pub(super) timeouts: Family<Outcome, Counter>,
    in_flight: Family<Endpoint, Gauge>,
    pub(super) duration: Family<Outcome, Histogram>,
    pub(super) request_size: Family<Endpoint, Histogram>,
    pub(super) response_size: Family<Outcome, Histogram>,
}

impl HttpMetrics {
    pub(super) fn active_requests(&self, endpoint: &Endpoint) -> Gauge {
        if let Some(gauge) = self.in_flight.get(endpoint) {
            return gauge.clone();
        }

        // Establish a zero baseline for each new endpoint before its first timeout.
        for status in [StatusCode::REQUEST_TIMEOUT, StatusCode::GATEWAY_TIMEOUT] {
            let outcome = Outcome {
                endpoint: endpoint.clone(),
                status_code: status.as_u16(),
            };
            drop(self.timeouts.get_or_create(&outcome));
        }

        self.in_flight.get_or_create_owned(endpoint)
    }

    pub(crate) fn register(registry: &mut Registry) -> Self {
        let metrics = Self {
            requests: Family::default(),
            timeouts: Family::default(),
            in_flight: Family::default(),
            duration: Family::new_with_constructor(|| Histogram::new(SECONDS)),
            request_size: Family::new_with_constructor(|| Histogram::new(BYTES)),
            response_size: Family::new_with_constructor(|| Histogram::new(BYTES)),
        };

        registry.register(
            "requests",
            "HTTP requests by response status",
            metrics.requests.clone(),
        );
        registry.register(
            "timeouts",
            "HTTP request and gateway timeouts",
            metrics.timeouts.clone(),
        );
        registry.register(
            "requests_in_flight",
            "Active HTTP requests",
            metrics.in_flight.clone(),
        );

        registry.register(
            "request_duration_seconds",
            "Time to HTTP response headers in seconds",
            metrics.duration.clone(),
        );
        registry.register(
            "request_size_bytes",
            "HTTP request body bytes read",
            metrics.request_size.clone(),
        );
        registry.register(
            "response_size_bytes",
            "HTTP response body bytes emitted",
            metrics.response_size.clone(),
        );

        metrics
    }
}
