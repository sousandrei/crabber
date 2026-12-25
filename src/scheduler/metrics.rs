use prometheus_client::{
    metrics::{counter::Counter, gauge::Gauge, histogram::Histogram},
    registry::Registry,
};

pub(crate) struct SchedulerMetrics {
    pub(super) active: Gauge,
    pub(super) completed: Counter,
    pub(super) failures: Counter,
    pub(super) duration: Histogram,
}

impl SchedulerMetrics {
    pub(crate) fn register(registry: &mut Registry) -> Self {
        let metrics = Self {
            active: Gauge::default(),
            completed: Counter::default(),
            failures: Counter::default(),
            duration: Histogram::new([0.01, 0.1, 0.5, 1., 5., 10., 30., 60., 300.]),
        };

        registry.register("active", "Currently running jobs", metrics.active.clone());
        registry.register(
            "completed",
            "Successful job executions",
            metrics.completed.clone(),
        );
        registry.register(
            "failures",
            "Failed job executions",
            metrics.failures.clone(),
        );
        registry.register(
            "duration_seconds",
            "Job execution time",
            metrics.duration.clone(),
        );
        metrics
    }
}
