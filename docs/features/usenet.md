# Usenet integration

SABnzbd is the only Usenet download client in the initial scope. Crabber manages indexer search directly, starting with NZBGeek.

## Acquisition

Crabber searches NZBGeek, ranks releases against the [current selection](../PLAN.md#what-the-user-wants) and retrieves the chosen NZB file. SABnzbd manages the Usenet server connection, retrieval, verification, repair and unpacking. Verify the resulting media after extraction because archive names alone may not identify the episodes inside.

After verification, [hard-link the selected videos](file-storage.md#delivering-media-to-jellyfin) into the same organized library used for torrents. Leave SABnzbd's completed filenames and job history intact. Check both paths before treating a completed job as missing.

Track the job ID, selected titles and verified output files in SQLite. Use the [shared refresh strategy](../architecture/reconciliation.md#events-and-polling) to show progress through post-processing. Confirm Jellyfin availability before offering Watch.

Retry a different release when the client confirms an unrecoverable release failure. Connection errors, unavailable storage and invalid credentials require separate recovery. Respect manual pauses. Removing client history alone leaves the selection and available files intact.

## Temporary space during unpacking

Crabber uses the indexer's reported release size for the [space reservation](file-storage.md#space-before-submission). SABnzbd may retain the archive while writing the extracted files. If its incomplete and complete folders share a volume, both can occupy space there at once. A release that passes the initial space check can still run out of room during unpacking.

In a small synthetic test, the largest sample across both folders contained a 33,014-byte ZIP, 32,768 bytes of extracted video and 2,422 bytes of other files. The total was 68,204 bytes. This measured file lengths, not allocated disk blocks. The overlap varies with the archive and folder placement. The result does not establish a general multiplier for NZB reservations.

## SABnzbd API

| Operation | [SABnzbd API](https://sabnzbd.org/wiki/advanced/api) |
| --- | --- |
| Connect | Use the server URL and full API key. |
| Submit | Upload the NZB using `addfile` and capture the returned job ID. |
| Observe | Query queue and history using job filters and the history change counter. |
| Locate output | Read the history entry's `storage` field. |
| Remove | Job deletion can request file removal. |

One NZB job is the [smallest removal unit](file-storage.md#removal-by-download). Verify what remains on disk before cleanup. Neither a category nor a client-reported folder establishes ownership of everything in it.
