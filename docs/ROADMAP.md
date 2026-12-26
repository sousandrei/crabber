# Crabber roadmap

The Rust workspace, local checks and push-to-main workflow are in place. Follow the [plan](PLAN.md) and [development conventions](architecture/project-structure.md#development-conventions) as each feature lands.

## Service foundations in place

1. Load and validate [configuration](features/configuration.md) from defaults, explicit YAML and environment variables.
2. Set up [logging](features/logging.md) with tracing, text and JSON output, and module filters.
3. Start the [HTTP server](features/http-server.md) with Tokio, Axum and Tower. Attach request tracing and request IDs.
4. Add [graceful shutdown](architecture/resilience.md#shutdown-and-restart) and [health probes](features/http-server.md#health-probes).
5. Expose [Prometheus metrics](features/metrics.md).
6. Add [SQLite, SQLx and Atlas migrations](features/database.md). Connect persisted settings below YAML and environment overrides.
7. Generate the [Connect RPC API and Scalar reference](features/http-server.md#code-generation) from Protobuf.

## 1. Discovery backend

The [discovery API](../proto/crabber/v1/discovery.proto) supports search, title details, collections, artwork and homepage feeds. Radarr, Skyhook, AniList and Whisparr provide metadata. A user-supplied TMDB key adds [homepage coverage](features/metadata.md#implementation-checks). Keep discovery usable without it.

## 2. qBittorrent

| Milestone | Scope | Status |
| --- | --- | --- |
| 2.1–2.4 | Connection, metadata inspection, file selection, stopped submission and durable ownership | Implemented |
| 2.5–2.6 | Shared incremental polling and [live progress](../proto/crabber/v1/download.proto) | Implemented |
| 2.7 | Inherited seeding limits and per-transfer overrides | Implemented. Indexer configuration follows later. |
| 2.8 | Active-time stall detection, peer recovery and replacement eligibility | Implemented for managed transfers. Automatic replacement depends on release selection. |
| 2.9 | [Whole-download removal and external changes](features/qbittorrent.md#removal-and-external-changes) | Backend implemented. Jellyfin notifications and automatic reacquisition follow with those integrations. |
| 2.10 | Exercise the full torrent flow in Docker | Next |

## Remaining work

3. Connect [SABnzbd](features/usenet.md) and verify NZB submission, post-processing, failure recovery and removal.

### 4. Direct indexer search and release selection

Crabber searches enabled sources directly and passes candidates to [release selection](features/release-selection.md). Add sources through Newznab, Torznab or [community Cardigann definitions](features/indexers.md#community-catalog). Users can run Crabber without Prowlarr.

| Milestone | Scope | Status |
| --- | --- | --- |
| 4.1 | Search concurrently, share cached results, rank releases and reserve space. Handle season fallback, replacement and reacquisition. | Backend implemented. NZBGeek search verified live. Torznab tested with local feeds. |
| 4.2 | Interpret Cardigann variables, conditions, search paths and request parameters. | Next. Basic keyword templates and select defaults work. |
| 4.3 | Parse HTML, JSON and XML responses. Apply selectors and ordered field filters to extract release details. | Partial. Basic HTML extraction and filters work. |
| 4.4 | Support API keys, simple username/password sign-in, cookies and reusable sessions. Configure [FlareSolverr](features/indexers.md#flaresolverr) once and enable it per source. | Partial. NZBGeek API keys work. The existing per-source FlareSolverr integration still needs shared configuration and verification. |
| 4.5 | Resolve direct links and definition-driven intermediate pages to torrents, magnets or NZBs. Audit compatibility and report unsupported features. | Partial. Direct downloads and an offline catalog checker exist. |

Track catalog entries, executable search definitions and live-verified sources separately. Measure coverage against the current archive without setting a percentage target.

Exclude site-specific Rust clients, complex multi-step authentication, interactive CAPTCHAs, browser automation inside Crabber and custom JavaScript execution. UNIT3D and Gazelle sources follow the same API or community-definition path as other sources.

### Later milestones

5. Choose the UI technology and build the homepage, live search and compact [title details](features/metadata.md#title-details-and-actions).
6. Connect [first-run setup](features/setup.md), Download, Watch and Delete end to end. Check interactive and preconfigured installations. Compare peak disk usage with the size of the media. Open the correct item from Watch and check that removal is reflected in Jellyfin.
7. Select an ongoing season and remove one separately downloaded episode. Verify the next wanted episode downloads when released and the removed one is no longer wanted. Check whole-pack removal for torrents and NZBs.
8. Refine stalled download recovery and [retention](features/retention.md). Check concurrent space reservations, early cleanup and recovery after missed notifications.
9. Verify installation and [updates](features/updates.md) on all [release targets](architecture/distribution.md#release-targets). Check native restart, Docker image replacement, persistent data, shared media paths and access to Jellyfin from other devices.

Later, add non-blocking [media health checks](features/media-health.md).

Future UX exploration — When a user chooses Download, consider whether to flag an existing title that may be the same work and help the user resolve the [ambiguous match](features/metadata.md#identity-and-matching).
