use std::time::Duration;

use prometheus_client::{
    encoding::EncodeLabelSet,
    metrics::{counter::Counter, family::Family, histogram::Histogram},
    registry::Registry,
};

#[derive(Clone, Debug, Hash, PartialEq, Eq, EncodeLabelSet)]
struct Label {
    source: &'static str,
}

#[derive(Clone)]
pub struct Metrics {
    attempts: Family<Label, Counter>,
    failures: Family<Label, Counter>,
    duration: Family<Label, Histogram>,
}

impl Metrics {
    /// Register once with the application registry and reuse across all sources.
    pub fn register(registry: &mut Registry) -> Self {
        let registry = registry.sub_registry_with_prefix("outbound");
        let metrics = Self {
            attempts: Family::default(),
            failures: Family::default(),
            duration: Family::new_with_constructor(|| {
                Histogram::new([0.01, 0.05, 0.1, 0.25, 0.5, 1., 2., 3., 5., 10., 15., 30.])
            }),
        };
        registry.register(
            "requests",
            "Outbound HTTP attempts",
            metrics.attempts.clone(),
        );
        registry.register(
            "failures",
            "Failed outbound HTTP attempts",
            metrics.failures.clone(),
        );
        registry.register(
            "request_duration_seconds",
            "HTTP attempt duration including response body",
            metrics.duration.clone(),
        );
        metrics
    }

    pub(super) fn record(&self, source: &'static str, duration: Duration, failed: bool) {
        let label = Label { source };
        self.attempts.get_or_create(&label).inc();
        self.failures
            .get_or_create(&label)
            .inc_by(u64::from(failed));
        self.duration
            .get_or_create(&label)
            .observe(duration.as_secs_f64());
    }
}
