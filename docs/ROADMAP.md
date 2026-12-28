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
| 2.7 | Seeding policy | qBittorrent controls seeding. |
| 2.8 | Active-time stall detection, peer recovery and replacement eligibility | Connected to release selection for managed transfers. |
| 2.9 | [Whole-download removal and external changes](features/qbittorrent.md#removal-and-external-changes) | Backend implemented, including Jellyfin notifications and reacquisition of wanted media. |
| 2.10 | Exercise the full torrent flow in Docker | Passed with a local test torrent and web seed. |

## 3. SABnzbd

The [Usenet backend](features/usenet.md) handles NZB submission, progress, post-processing, failure recovery and removal. Verified the [SABnzbd lifecycle](../src/usenet/tests.rs) with a local NNTP fixture.

## 4. Direct indexer search and release selection

Crabber searches enabled sources directly and passes candidates to [release selection](features/release-selection.md). Add sources through Newznab, Torznab or [community Cardigann definitions](features/indexers.md#community-catalog). Users can run Crabber without Prowlarr.

| Milestone | Scope | Status |
| --- | --- | --- |
| 4.1 | Search concurrently, share cached results, rank releases and reserve space. Handle season fallback, replacement and reacquisition. | Backend implemented. NZBGeek search verified live. Torznab tested with local feeds. |
| 4.2 | Interpret Cardigann variables, conditions, search paths and request parameters. | Implemented for supported templates, including multiple search paths and repeated categories. |
| 4.3 | Parse HTML, JSON and XML responses. Apply selectors and ordered field filters to extract release details. | Implemented for supported selectors and filters across all three formats. |
| 4.4 | Support API keys, simple username/password sign-in, cookies and reusable sessions. Configure [FlareSolverr](features/indexers.md#flaresolverr) once and enable it per source. | Implemented. Verified FlareSolverr in Docker against a local test page. |
| 4.5 | Resolve direct links and definition-driven intermediate pages to torrents, magnets or NZBs. Audit compatibility and report unsupported features. | Implemented for direct downloads and supported intermediate pages. The [catalog checker](../crates/cardigann/examples/check_catalog.rs) reports the first blocker per definition. |

The last offline check compiled search plans for 222 of 588 definitions in the v11 archive. This measures template support only. Track live verification separately and rerun the checker when the archive changes.

Exclude site-specific Rust clients, complex multi-step authentication, interactive CAPTCHAs, browser automation inside Crabber and custom JavaScript execution. UNIT3D and Gazelle sources follow the same API or community-definition path as other sources.

## Jellyfin backend

[Media organization](features/file-storage.md#delivering-media-to-jellyfin) uses hard links for both download clients and separate Jellyfin libraries. Watch opens the movie or series. Verify recovery from a missing client or library path, protection of externally replaced files and setup checks on each supported filesystem.

[Sign-in and library discovery](../proto/crabber/v1/access.proto) and [Watch links](../proto/crabber/v1/discovery.proto) are available. The [service account](features/jellyfin.md#connection-and-sign-in) handles background work after logout and restart. Verified library changes after a headless restart against Jellyfin 12.4.0 in Docker. Tests cover session renewal, scoped polling and skipping existing episodes without claiming ownership.

## 5. Web interface

The [React frontend](architecture/frontend.md) includes Storybook components, Discover, search, [title details](features/metadata.md#title-details-and-actions), My Media, Activity and administration. The separate adult catalog uses Whisparr and AniList. Trending and upcoming adult anime come from AniList.

## 6. Setup and the download lifecycle

[Setup](features/setup.md) supports interactive configuration and deployment settings. Jellyfin and storage are required. Download clients are optional. The [selection API](../proto/crabber/v1/selection.proto) connects Download, Cancel and Delete to the signed-in user and shared selection. Activity combines [client progress](../proto/crabber/v1/download.proto) with Jellyfin indexing and recent completions.

Run `task dev:lifecycle` to verify both setup paths, HTTP-only session persistence across restart, duplicate request handling, a private qBittorrent transfer, peak media storage, the exact Jellyfin Watch target and removal from all three services. The [SABnzbd tests](../src/usenet/tests.rs) exercise Usenet separately with local fixtures.

## Remaining milestones

7. Select an ongoing season and remove one separately downloaded episode. Verify the next wanted episode downloads when released and the removed one is no longer wanted. Check whole-pack removal for torrents and NZBs.
8. Refine stalled download recovery and [retention](features/retention.md). Check concurrent space reservations, early cleanup and recovery after missed notifications.
9. Verify installation and [updates](features/updates.md) on all [release targets](architecture/distribution.md#release-targets). Check native restart, Docker image replacement, persistent data, shared media paths and access to Jellyfin from other devices.

Later, add non-blocking [media health checks](features/media-health.md).

Future UX exploration — When a user chooses Download, consider whether to flag an existing title that may be the same work and help the user resolve the [ambiguous match](features/metadata.md#identity-and-matching).
