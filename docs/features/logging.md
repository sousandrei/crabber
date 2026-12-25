# Logging

Support structured logs for cloud ingestion and readable text logs with optional color.

Use `tracing` for structured events and spans, and `tracing-subscriber` for filtering and formatting. Apply `tower_http::trace::TraceLayer` to the Axum router for HTTP request tracing.

## Defaults

| Setting | Native | Docker |
| --- | --- | --- |
| Level | `info` | `info` |
| Format | Text | JSON, one object per line |
| Color | Automatic terminal detection | No color in JSON |

Write to stdout with UTC timestamps in RFC 3339 format. File logging is disabled by default. Include a request ID on request-related events and redact sensitive data.

## Configuration

Example native settings

```yaml
logging:
  level: info
  format: text
  color: auto
```

The level supports per-module filters. For example, `CRABBER_LOGGING_LEVEL=info,crabber::indexer=debug` enables debug events for the indexer while keeping other modules at info.
