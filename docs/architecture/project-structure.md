# Rust project structure

Crabber uses a Cargo workspace. The root application in `src/` coordinates the system. Independent library crates live under `crates/`. Both paths are relative to the [Rust repository](../../).

## When to create a crate

Keep application-specific code in a module under `src/` by default. Extract a crate when it has a clear responsibility and can do its job without knowing how Crabber or its other integrations work.

The application depends on the independent crates. Those crates do not depend on the application. The application owns business rules, [selection reconciliation](../PLAN.md#what-the-user-wants) and decisions that span integrations.

## Development conventions

Use Conventional Commits for every commit. Run cargo-machete locally through `task deps` after dependency changes. Keep cargo test as the default runner and evaluate cargo-nextest later.

Use Rust 2024 and the latest stable toolchain locally and in CI. No separate minimum compiler version is promised. Put shared dependencies in the workspace and unique ones in the crate that uses them. Inherit workspace lints and keep Cargo.lock under version control.

Use thiserror for typed failures when a caller must decide how to recover. Use anyhow for context at startup and CLI boundaries. Preserve the underlying cause.

Use Taskfile for local commands. Before pushing to main, run formatting, pedantic Clippy with warnings denied, compilation and tests. GitHub Actions repeats those checks on pushes to main with cached dependencies and build outputs. Defer release builds, dependency policy checks and pull request workflows.

Focus unit tests on complex decisions, orchestration and edge cases. Use cargo test, Tokio's test attribute for async work and tempfile for isolated database tests. Report coverage without enforcing a threshold. Defer external integration, HTTP and end-to-end suites until needed.

## Jellyfin

`crates/jellyfin/` owns the typed HTTP client, authentication calls, library queries and WebSocket messages. The application in `src/` owns [setup, matching and reconciliation](../features/jellyfin.md), including how Jellyfin identities map to Crabber roles.

## qBittorrent

`crates/qbittorrent/` exposes typed client operations. The application owns [release selection, progress scheduling, recovery and cleanup](../features/qbittorrent.md), including which torrents belong to Crabber.

## Usenet

`crates/sabnzbd/` exposes SABnzbd's typed API for authentication, submission, queue and history operations. The application owns [Usenet search and acquisition](../features/usenet.md), starting with NZBGeek. SABnzbd needs no knowledge of the indexer.

## Indexers

`crates/newznab/` implements the Newznab and Torznab clients. `crates/cardigann/` interprets community definitions. The application coordinates [search, caching and rate limits](../features/indexers.md) across sources and ranks the results.
