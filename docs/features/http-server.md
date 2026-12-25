# HTTP server and API

Native and Docker installations listen for HTTP on `0.0.0.0:2722` by default. There is no network access toggle during onboarding. Users can override the address and port in [configuration](configuration.md) and put a reverse proxy in front for HTTPS.

The default listens on all IPv4 interfaces. In Docker, port publishing controls which host interfaces forward traffic to the container.

[Local development sign-in](access.md#local-development-sign-in) overrides the default host and requires a loopback listener.

## HTTP stack

- **Axum** routes HTTP requests and hosts the Connect RPC service alongside the web UI.
- **Tower** is the middleware model shared by Axum and Connect RPC. Crabber uses it for [HTTP tracing](logging.md).
- **Connect RPC** serves the application API. Protobuf defines the services and messages from which we generate server interfaces and clients.

## Code generation

Use the Buf CLI (`buf generate`) to generate code from the Protobuf definitions. Keep the `.proto` files and Buf configuration in Git. Ignore generated code and regenerate it from those inputs when building from a fresh checkout.

## API documentation

Generate the OpenAPI specification from the same Protobuf definitions as the application API. Use Scalar to present the specification as an interactive reference.

## Live updates

Use Connect RPC server streaming to deliver download progress and other background updates to the UI. The client subscribes once per session and receives typed Protobuf events. After a disconnect, it reconnects and refreshes the current state to recover any missed changes.

The UI tells Crabber which items are visible as the user navigates. Refresh those statuses immediately on opening or returning to a view. Share updates across sessions using [scoped background checks](../architecture/reconciliation.md#events-and-polling).

## Health probes

Expose minimal unauthenticated responses without service details. Return 200 on success and 503 when a check fails.

- `GET /health/live` checks that the process can respond. Dependency outages alone never fail liveness.
- `GET /health/ready` succeeds when Crabber can serve setup or ordinary requests. It fails during initialization, shutdown and [critical failures](../architecture/resilience.md#what-stays-available). Individual integration outages leave it ready.

Keep the [Prometheus endpoint](metrics.md#prometheus-endpoint) separate from the probes.

## HTTP metrics

Follow the [shared Prometheus conventions](metrics.md#shared-conventions).

| Metric | Type | Measurement |
| --- | --- | --- |
| `crabber_http_requests_total` | Counter | Requests by outcome, used for throughput and error rates |
| `crabber_http_requests_in_flight` | Gauge | Currently active requests |
| `crabber_http_request_duration_seconds` | Histogram | Request latency |
| `crabber_http_request_size_bytes` | Histogram | Incoming payload size |
| `crabber_http_response_size_bytes` | Histogram | Outgoing payload size |
| `crabber_http_timeouts_total` | Counter | Requests that timed out |

Use `method` and the matched `route` template. Include `status_code` where a response status is available and `rpc_service` and `rpc_method` for Connect calls. Measure long-lived streams separately so their lifetimes do not skew ordinary request latency.

### Histogram buckets

- Duration in seconds — `0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1, 2.5, 5, 10, 30`.
- Request and response payloads — 256 B, 1 KB, 4 KB, 16 KB, 64 KB, 256 KB, 1 MB, 4 MB, 16 MB and 64 MB.
