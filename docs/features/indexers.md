# Indexers

Crabber connects directly to enabled indexers and sends candidates to [release selection](release-selection.md). Implement Newznab for Usenet and Torznab for torrents as clients in one crate. Start Usenet coverage with NZBGeek. Development and deployment require no existing indexer manager.

## Setup

Administrators select a preset, enter the required credentials and test the connection. Discover supported searches and categories where the source exposes them. Store settings in SQLite. Protect credentials at rest and keep secrets, including keys embedded in result URLs, out of logs and UI responses.

Make the preset usable with credentials alone where possible. Support API keys, simple username/password sign-in and cookies. Reuse sessions where supported. Keep endpoint overrides, priorities, rate limits, timeouts and [seeding overrides](qbittorrent.md#seeding) in advanced settings.

## FlareSolverr

Crabber supports FlareSolverr as a separate container. Administrators configure its URL once and enable it for individual sources that require it. Other sources use direct HTTP and keep working if FlareSolverr is unavailable. Reuse sessions and cookies where supported, keeping them isolated by source.

## Community catalog

Implement Cardigann in a dedicated crate. Fetch the [community definitions](https://github.com/Prowlarr/Indexers) daily and on manual refresh. Validate updates before activation and keep the last working definitions cached locally if an update fails. Filter by supported capabilities, language, category and availability. Administrators choose which sources to enable. Updating the catalog does not enable new sources or query every listed site.

## Search

Search all eligible enabled sources concurrently within a shared budget. Apply a global request rate limit across users and background work alongside per-indexer limits. Bound simultaneous work separately. Honor stricter provider limits and back off on temporary failures. Surface credential failures to administrators.

Combine identical in-flight searches so concurrent viewers share one upstream request. Cache results per source and normalized query, including category, identifiers and episode scope. Reuse the results across viewers and apply the requested preferences afterward. Invalidate affected entries when a source changes. Distinguish a successful empty search from a timeout or partial failure.

| Initial setting | Value |
| --- | --- |
| Global outbound indexer rate across all users and jobs | 10 requests per second |
| Concurrent indexer requests across Crabber | 5 |
| Concurrent requests per indexer | 2 |
| Per-request timeout | 10 seconds |
| Automatic selection deadline | 5 seconds |
| Successful results | 5 minutes |
| Empty results | 1 minute |
| Source capabilities | 24 hours |

Use available results at the deadline. A late response can populate the cache but must not start a second acquisition.
