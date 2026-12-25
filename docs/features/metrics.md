# Metrics

Use `prometheus-client` directly. Each module defines its own measurements in its feature document. See [HTTP metrics](http-server.md#http-metrics) for the server.

## Prometheus endpoint

Expose Prometheus metrics at `GET /metrics` on Crabber's [HTTP server](http-server.md). The cluster's Prometheus instance scrapes this endpoint. Crabber can run without a scraper and requires no OpenTelemetry collector.

## Shared conventions

- Name metrics `crabber_<module>_<measurement>` in snake case. Append the unit where applicable, such as `_seconds` or `_bytes`. Counter names end in `_total`.
- Use counters for cumulative events, gauges for current values and histograms for distributions. Define bucket boundaries in code and calculate percentiles such as p95 in Prometheus.
- Keep label values bounded. Omit user IDs, media titles, filenames, request IDs and raw URLs.
