# Crabber

Crabber is a self-hosted companion for Jellyfin. It aims to bring the everyday tasks of Seerr, Radarr, Sonarr, Prowlarr and Cleanuparr into a single application.

**Early development.** Crabber starts an HTTP server on `0.0.0.0:2722` by default. Set `CRABBER_SERVER_HOST=127.0.0.1` for local-only access. The [discovery API](proto/crabber/v1/discovery.proto) and [live download progress](proto/crabber/v1/download.proto) are available. Sign-in, the web interface and end-to-end acquisition are still in development.

Use `GET /health/live` to check that the server responds and `GET /health/ready` to check that it can accept work. The probes return an empty response with HTTP 200 on success or 503 when unavailable.

The [Connect RPC system service](proto/crabber/v1/system.proto) reports the running version and uptime. It is accessible without signing in. To try it locally, run `curl -H "Content-Type: application/json" -d "{}" http://localhost:2722/crabber.v1.SystemService/GetSystemInfo`. Connect clients can also subscribe to `WatchSystemInfo`.

Open [the interactive API reference](http://localhost:2722/docs) to try a JSON request or download the [OpenAPI document](http://localhost:2722/openapi.json). Both are built into Crabber. Streaming requests require a Connect client.

When building from source, install [Buf and the generators](CONTRIBUTING.md#rpc-development) first.

Point Prometheus at `GET /metrics` on the same port for [HTTP metrics](docs/features/http-server.md#http-metrics). Scraping is optional.

Press Ctrl+C to stop Crabber. On Linux and macOS, you can also send SIGTERM. Crabber marks itself unready, stops accepting connections and gives in-flight requests up to ten seconds to finish.

Run `cargo run` with defaults or `cargo run -- --config settings.yaml` with an explicit file. See [configuration](docs/features/configuration.md) and [logging](docs/features/logging.md) for examples. Set `CRABBER_LOGGING_FORMAT=json` for structured output.

Crabber creates `crabber/crabber.db` in your operating system's local application data directory. Override the file with `database.path` in YAML or `CRABBER_DATABASE_PATH` in the environment. For containers, use `/config/crabber.db` on a persistent volume. SQLite and migrations are embedded. Before upgrading an existing schema, Crabber saves a snapshot under `backups/migrations` beside the database.

Daily backups run on startup and at midnight UTC, keeping one snapshot per day for seven days. Run `crabber backup` with the same configuration to create a separate manual snapshot and print its location. See [manual restoration](docs/guides/restore.md) for recovery.

## How it will work

1. Connect your Jellyfin server, choose a media folder and add a download client and compatible indexer.
2. Browse or search for a movie or series, choose a quality preset and select **Download**.
3. Follow progress in Crabber and select **Watch** to open Jellyfin.
4. Remove downloads yourself or set a retention policy to recover space automatically.

Crabber will run as a single executable or Docker container. You will need Jellyfin and either qBittorrent for torrents or SABnzbd for Usenet. Existing Jellyfin media stays outside Crabber's cleanup rules.

Explore the [project plan](docs/PLAN.md), [features](docs/FEATURES.md) and [roadmap](docs/ROADMAP.md). For local development, see [Contributing](CONTRIBUTING.md).
