# Crabber roadmap

The Rust workspace, local checks and push-to-main workflow are in place. Follow the [plan](PLAN.md) and [development conventions](architecture/project-structure.md#development-conventions) as each feature lands.

## Service foundations

1. Load and validate [configuration](features/configuration.md) from defaults, explicit YAML and environment variables.
2. Set up [logging](features/logging.md) with tracing, text and JSON output, and module filters.
3. Start the [HTTP server](features/http-server.md) with Tokio, Axum and Tower. Attach request tracing and request IDs.
4. Add [graceful shutdown](architecture/resilience.md#shutdown-and-restart) and [health probes](features/http-server.md#health-probes).
5. Expose [Prometheus metrics](features/metrics.md).
6. Add [SQLite, SQLx and Atlas migrations](features/database.md). Connect persisted settings below YAML and environment overrides.
7. Generate the [Connect RPC API and Scalar reference](features/http-server.md#code-generation) from Protobuf.

## Discovery and acquisition

1. Fetch movie and series metadata and verify coverage for all four [homepage feeds](features/metadata.md#implementation-checks).
2. Choose the UI technology and build the homepage, live search and compact [title details](features/metadata.md#title-details-and-actions).
3. Connect [qBittorrent](features/qbittorrent.md) and show live progress.
4. Connect [SABnzbd](features/usenet.md) and verify NZB submission, post-processing, failure recovery and removal.
5. Build [direct indexer search](features/indexers.md) and [release selection](features/release-selection.md) with Newznab, Torznab, Cardigann and NZBGeek.
6. Connect [first-run setup](features/setup.md), Download, Watch and Delete end to end. Check interactive and preconfigured installations. Compare peak disk usage with the size of the media. Open the correct item from Watch and check that removal is reflected in Jellyfin.
7. Select an ongoing season and remove one separately downloaded episode. Verify the next wanted episode downloads when released and the removed one is no longer wanted. Check whole-pack removal for torrents and NZBs.
8. Refine stalled download recovery and [retention](features/retention.md). Check concurrent space reservations, early cleanup and recovery after missed notifications.
9. Verify installation and [updates](features/updates.md) on all [release targets](architecture/distribution.md#release-targets). Check native restart, Docker image replacement, persistent data, shared media paths and access to Jellyfin from other devices.

Later, add non-blocking [media health checks](features/media-health.md).

Future UX exploration — When a user chooses Download, consider whether to flag an existing title that may be the same work and help the user resolve the [ambiguous match](features/metadata.md#identity-and-matching).
