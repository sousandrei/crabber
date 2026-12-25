# Usenet integration

SABnzbd is the only Usenet download client in the initial scope. Crabber manages indexer search directly, starting with NZBGeek.

## Acquisition

Crabber searches NZBGeek, ranks releases against the [current selection](../PLAN.md#what-the-user-wants) and retrieves the chosen NZB file. SABnzbd manages the Usenet server connection, retrieval, verification, repair and unpacking. Verify the resulting media after extraction because archive names alone may not identify the episodes inside.

Track the job ID, selected titles and verified output files in SQLite. Use the [shared refresh strategy](../architecture/reconciliation.md#events-and-polling) to show progress through post-processing. Confirm Jellyfin availability before offering Watch.

Retry a different release when the client confirms an unrecoverable release failure. Connection errors, unavailable storage and invalid credentials require separate recovery. Respect manual pauses. Removing client history alone leaves the selection and available files intact.

## SABnzbd API

| Operation | [SABnzbd API](https://sabnzbd.org/wiki/advanced/api) |
| --- | --- |
| Connect | Use the server URL and full API key. |
| Submit | Upload the NZB using `addfile` and capture the returned job ID. |
| Observe | Query queue and history using job filters and the history change counter. |
| Locate output | Read the history entry's `storage` field. |
| Remove | Job deletion can request file removal. |

One NZB job is the [smallest removal unit](file-storage.md#removal-by-download). Verify what remains on disk before cleanup. Neither a category nor a client-reported folder establishes ownership of everything in it.
