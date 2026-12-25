# Runtime failures and recovery

## What stays available

Pause work that depends on a failed integration. Keep other work running and preserve pending operations in SQLite. An outage never resets setup.

| Failure | Response |
| --- | --- |
| Jellyfin | Existing sessions can continue operations that need no fresh Jellyfin state. Suspend new sign-ins and actions requiring verified library or playback data. |
| qBittorrent or SABnzbd | Pause work for that client. The other protocol remains available. Check outstanding submissions before considering replacements. |
| Indexer or FlareSolverr | Skip affected sources and search the others. Distinguish partial results from an empty search. |
| Metadata provider | Use cached data and other configured sources where applicable. |
| FFmpeg or FFprobe | Suspend media verification. |
| SQLite unavailable or unusable | Stop normal application work and show the critical status page. |
| Configured media storage disconnected or unexpected file loss suggests a storage failure | Stop normal application work and show the critical status page until storage is verified. |

A critical failure blocks ordinary API actions and background work as well as the UI. Keep diagnostics, health probes and recovery checks available while the process can respond. Never interpret an unavailable volume or a suddenly empty mount as a request to reacquire or clean up the library. Once storage is healthy, a confirmed individual missing download follows [normal reconciliation](reconciliation.md#recovery).

## Shared retry policy

Track availability per configured integration. During an outage, one connectivity check serves all waiting operations. Back off from 5 seconds, doubling with jitter up to 5 minutes. Reset after success and resume pending work with bounded concurrency. A visible view can request a shared check within rate limits.

| Operation | Initial timeout |
| --- | --- |
| Establish a connection | 3 seconds |
| Jellyfin and download client requests | 5 seconds |
| Metadata and indexer requests | 10 seconds |
| Artwork downloads | 15 seconds |
| Application update download | 5 minutes |

Streaming connections use inactivity and reconnection handling. Preserve the [indexer selection deadline](../features/indexers.md) and [download recovery schedule](../features/qbittorrent.md). A disconnected client provides no evidence that a transfer has stalled.

Retry safe operations on connection failures, timeouts and temporary server errors. Respect Retry-After on HTTP 429. Report authentication or permission failures for correction. Interpret 404 in context and avoid repeating invalid requests. If a submission times out, check the client for the job before sending it again.

## Shutdown and restart

On termination or update, become unready, stop accepting normal requests and scheduling work, then allow up to 10 seconds total to finish in-flight operations, persist outstanding work and close SQLite. Leave external downloads running. Persist intent before external changes so a forced exit can use the same [startup recovery](reconciliation.md#recovery).

## User feedback

Stay silent when healthy. During partial outages, show a warning next to affected actions and a clickable warning that opens the status page. Explain what failed, what still works, which features are suspended and whether Crabber will retry or needs action. Clear resolved warnings.

For critical failures, replace the application with the status page. It must remain usable without querying the failed dependency. Show the problem and recovery guidance, including the [manual restore guide](../guides/restore.md) for database damage.
