# Crabber features

These features describe the intended experience. See the [plan](PLAN.md) for architectural decisions and the [roadmap](ROADMAP.md) for implementation order.

The API supports [Jellyfin sign-in](../proto/crabber/v1/access.proto), discovery, Watch links and [live download progress](../proto/crabber/v1/download.proto) for both clients. Search, release selection, acquisition and whole-download removal work internally. The web interface, setup wizard and RPCs for Download, Cancel and Delete are still ahead.

## What the user can do

| Action | Expected behavior |
| --- | --- |
| Set up Crabber | Complete [one setup wizard](features/setup.md) before browsing. Use preconfigured values and test connections before saving. |
| Browse | Browse [trending and upcoming movies and series](features/metadata.md). Search while typing or press Enter for immediate results. Show original titles and Jellyfin availability. Keep adult browsing and search in a separate mode when enabled. |
| Set up downloads | Pick an [indexer](features/indexers.md) by name and connect a client. Ask only for missing credentials and test access to completed files. For [Usenet](features/usenet.md), configure NZBGeek in Crabber and connect SABnzbd. |
| Choose quality | Offer 720p, 1080p (default), 4K and Max. Remember the user's last audio and flexibility choices. Check free space when [selecting a release](features/release-selection.md). |
| Download | Add the title to [what the user wants](PLAN.md#what-the-user-wants). Acquire missing media as soon as available. An unreleased title stays selected without a separate Follow action. Show progress and offer Cancel. |
| Watch | Open the matching item in the user's Jellyfin installation. A finished download may still be waiting for Jellyfin to index it. Keep showing progress during that gap so the user won't start a duplicate download. |
| Edit selection | Selecting a season can result in one pack or many jobs. Removing a separately downloaded episode updates the selection without changing which other episodes are wanted. For a pack, show which episodes belong together and offer removal of the whole pack. |
| Delete or cancel | Offer these actions only for Crabber-managed downloads. Remove the affected titles from the selection immediately, stop retries and clean up [whole downloads](features/file-storage.md#removal-by-download). [Existing Jellyfin media](features/jellyfin.md#existing-media) stays watchable and untouched. |
| Recover stalled downloads | Automatically try another matching release after sustained inactivity. If none is available, retry later. Show the next retry time and allow immediate retry. |
| Clean up | Apply [retention presets and overrides](features/retention.md). When a download will not fit, offer [early cleanup](features/file-storage.md#space-before-submission) for the user to confirm. Expiry uses the same removal process as Delete. |
| Update | Administrators can [update and restart](features/updates.md) a native installation from the UI. Docker deployments show an image update notice. |
| Check service status | Show [problems and affected features](architecture/resilience.md#user-feedback) only while something is wrong. Critical failures replace the app with the status page. |
| Back up and restore | Create [daily, pre-migration and manual backups](features/database.md#backup-and-recovery). Restore a snapshot [manually](guides/restore.md) with the matching encryption files. |

Jellyfin owns library metadata, watch history and playback. Crabber tracks acquisition and cleanup. If Jellyfin is unreachable, library availability is unknown.

## Where to look in the reference repos

- **Seerr** — [discovery](https://github.com/seerr-team/seerr/blob/324893f75b22a1d5821d4dc8e39b2de3d8bd5771/server/routes/discover.ts) and [requests](https://github.com/seerr-team/seerr/blob/324893f75b22a1d5821d4dc8e39b2de3d8bd5771/server/routes/request.ts) for the browse-to-request flow.
- **Radarr** — [movie import](https://github.com/Radarr/Radarr/blob/720d80b20953406f8c71c3b62564606d6f52092c/src/NzbDrone.Core/MediaFiles/MovieImport/ImportApprovedMovie.cs) and [file transfer](https://github.com/Radarr/Radarr/blob/720d80b20953406f8c71c3b62564606d6f52092c/src/NzbDrone.Core/MediaFiles/MovieFileMovingService.cs) for matching and storage decisions.
- **Sonarr** — [episode monitoring](https://github.com/Sonarr/Sonarr/blob/f8e9c8e6c363f4d8a225332f772afcff858f1109/src/NzbDrone.Core/Tv/EpisodeMonitoredService.cs) and [episode file handling](https://github.com/Sonarr/Sonarr/blob/f8e9c8e6c363f4d8a225332f772afcff858f1109/src/NzbDrone.Core/MediaFiles/EpisodeFileMovingService.cs) for season changes and imports.
- **Prowlarr** — [Torznab](https://github.com/Prowlarr/Prowlarr/blob/3b8f0d5dffdf150ea70ae07db0c80c9fc3bce792/src/NzbDrone.Core/Indexers/Definitions/Torznab/Torznab.cs) and [Newznab](https://github.com/Prowlarr/Prowlarr/blob/3b8f0d5dffdf150ea70ae07db0c80c9fc3bce792/src/NzbDrone.Core/Indexers/Definitions/Newznab/Newznab.cs) for compatible search endpoints.
- **Cleanuparr** — [queue cleanup](https://github.com/cleanuparr/cleanuparr/blob/651a6eb6a69a9dfca5b1e743726d8d14a9797f62/code/backend/Cleanuparr.Infrastructure/Features/Jobs/QueueCleaner.cs) and [download cleanup](https://github.com/cleanuparr/cleanuparr/blob/651a6eb6a69a9dfca5b1e743726d8d14a9797f62/code/backend/Cleanuparr.Infrastructure/Features/Jobs/DownloadCleaner.cs) for stalled transfers and cleanup conditions.
