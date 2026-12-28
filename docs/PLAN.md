# Crabber plan

Build a Rust service with a web UI for discovery, acquisition and cleanup. Keep setup simple for people running it locally or in Docker. Provide live feedback and let users change their selections without starting over.

Jellyfin is the source of truth for the media library and handles playback. Crabber delivers completed media to the library and links **Watch** to the corresponding Jellyfin item. Keep Crabber's application data separate from shared media.

Use the [configured media folder](features/file-storage.md#delivering-media-to-jellyfin) and aim to keep peak disk usage close to the size of the media.

## Implementation order

Build the backend first, then the [React and TypeScript frontend](architecture/frontend.md) against the generated Connect RPC clients. Finish with distribution and releases. Follow the [roadmap](ROADMAP.md) for milestones and integration status.

Crabber searches [indexers directly](features/indexers.md), [selects releases](features/release-selection.md) and dispatches them to [qBittorrent](features/qbittorrent.md) or [SABnzbd](features/usenet.md). Keep a stalled download until a suitable replacement is ready.

A hidden [Jellyfin service account](features/jellyfin.md#connection-and-sign-in) handles background library queries, file notifications and WebSocket updates independently of interactive sessions. The first administrator sign-in provisions it.

## Service foundations

Start with [configuration](features/configuration.md) and [logging](features/logging.md). Resolve settings per field from built-in defaults, shared SQLite settings, explicit YAML and finally environment variables. Keep user preferences in SQLite. Reject invalid configuration at startup.

Run one Tokio application with an [Axum and Tower HTTP server](features/http-server.md), [health probes and graceful shutdown](architecture/resilience.md), and [Prometheus metrics](features/metrics.md). Use embedded SQLite with SQLx and Atlas-generated [migrations](features/database.md#schema-changes). Generate the Connect RPC API from Protobuf with Buf and serve the OpenAPI reference through Scalar.

Complete [setup](features/setup.md) before normal use. Connect Jellyfin, confirm storage and choose retention. Downloads are optional. Each enabled client needs a compatible indexer. Preconfigured deployments skip questions already answered and validated.

## What the user wants

The selection is shared across the installation. [Viewers and admins](features/access.md) can both change it. Only admins can change system settings.

Crabber alone controls the shared selection. Download adds to it and Delete removes from it. Changes in a download client, Jellyfin or the filesystem affect observed availability only. If wanted media disappears, confirm it is missing before acquiring it again.

Selecting a [collection](features/metadata.md#media-and-collections) selects its known media units, including unreleased ones. Each unit has one shared selection even when several collections contain it. Deleting a unit clears that selection everywhere and leaves its catalog memberships intact. [Whole-download removal rules](features/file-storage.md#removal-by-download) still apply.

| Selected collection | Automatically select future additions |
| --- | --- |
| Series | Yes |
| Season | Yes |
| Movie franchise | No |
| Specials | No |

Track [future additions](features/database.md#selection-and-downloads) separately. If someone deletes a separately downloaded episode from an ongoing season, the next new episode is still selected. Refreshing the season leaves the deleted episode unselected.

Apply the following rules to each media unit.

| Wanted | Present | Action |
| --- | --- | --- |
| Yes | Yes | Keep it unless the user opted into a [quality upgrade](features/release-selection.md#request-controls) that is now available or a [confirmed defect](features/media-health.md#replacement) warrants replacement. |
| Yes | No | Acquire it when available. Wait if unreleased or already in progress. |
| No | Yes | Clean up the managed download. |
| No | No | Cancel any outstanding acquisition and otherwise do nothing. |

Crabber manages only downloads it initiated. [Existing Jellyfin media](features/jellyfin.md#existing-media) counts as available and stays outside cleanup, even when selected. If availability is unknown, establish the actual state before acting.

After verification, [organize managed videos](features/file-storage.md#delivering-media-to-jellyfin) with hard links. The client keeps its original paths and Jellyfin sees a separate movie and series layout. Confirm availability in Jellyfin before offering Watch. Check both paths before reacquiring a missing download.

Before Delete, show every title in the [removal unit](features/file-storage.md#removal-by-download). Clear the confirmed selection first and retry failed cleanup independently. If a torrent disappears outside Crabber, preserve the selection and check for retained files. Notify Jellyfin separately after a verified change.

## Background execution

Use [event-driven reconciliation](architecture/reconciliation.md) with Tokio and SQLite. Check affected items immediately, refresh visible status on demand and reserve full checks for routine reconciliation.

For [internal communication](architecture/internal-communication.md), prefer direct calls. Publish events only for independent consumers that exist or ship with the event.

## Metadata providers

Use Radarr Metadata for movies, Sonarr Skyhook for series, AniList for anime and Whisparr Metadata for adult movies and scenes. An optional user-supplied TMDB key adds homepage discovery feeds. See [discovery metadata](features/metadata.md) for provider priority, title identity and caching.

## Rust project structure

The application in `src/` coordinates independent crates under `crates/`. See [Project structure](architecture/project-structure.md) for when to extract a crate and which responsibilities stay in the application.

## Service notes

- [First-run setup and validation](features/setup.md)
- [Runtime failures and recovery](architecture/resilience.md)
- [Database backups](features/database.md#backup-and-recovery) and [manual restoration](guides/restore.md)
- [Shared library and roles](features/access.md)
- [Jellyfin integration](features/jellyfin.md)
- [Indexer setup and search](features/indexers.md)
- [Release selection](features/release-selection.md)
- [Retention and cleanup](features/retention.md)
- [Media health checks](features/media-health.md) (future)
- [qBittorrent integration](features/qbittorrent.md)
- [Usenet integration with SABnzbd and direct NZBGeek search](features/usenet.md)
- [HTTP server and generated API](features/http-server.md)
- [Configuration](features/configuration.md)
- [Logging](features/logging.md)
- [Metrics](features/metrics.md)
- [Database](features/database.md)
- [File storage](features/file-storage.md)

## Distribution

Ship [one executable per platform](architecture/distribution.md) with the UI, API reference, SQLite and migrations embedded. [Application updates](features/updates.md) restart native installations on request. Docker deployments receive an image update notice.

See [features](FEATURES.md) and [roadmap](ROADMAP.md).
