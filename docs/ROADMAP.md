# Crabber roadmap

The order reflects the initial direction. Technology choices remain open in the [plan](PLAN.md).

1. Flesh out the service foundations, fetch movie and series metadata and verify coverage for all four [homepage feeds](features/metadata.md#implementation-checks).
2. Choose the UI technology and build the homepage, live search and compact [title details](features/metadata.md#title-details-and-actions).
3. Connect a torrent client and show live progress.
4. Connect [SABnzbd](features/usenet.md) and verify NZB submission, post-processing, failure recovery and removal.
5. Build [direct indexer search](features/indexers.md) and [release selection](features/release-selection.md) with Newznab, Torznab, Cardigann and NZBGeek.
6. Connect [first-run setup](features/setup.md), Download, Watch and Delete end to end. Check interactive and preconfigured installations. Compare peak disk usage with the size of the media. Open the correct item from Watch and check that removal is reflected in Jellyfin.
7. Select an ongoing season and remove one separately downloaded episode. Verify the next wanted episode downloads when released and the removed one is no longer wanted. Check whole-pack removal for torrents and NZBs.
8. Refine stalled download recovery and [retention](features/retention.md). Check concurrent space reservations, early cleanup and recovery after missed notifications.
9. Verify installation and [updates](features/updates.md) on all [release targets](architecture/distribution.md#release-targets). Check native restart, Docker image replacement, persistent data, shared media paths and access to Jellyfin from other devices.

Later, add non-blocking [media health checks](features/media-health.md).
