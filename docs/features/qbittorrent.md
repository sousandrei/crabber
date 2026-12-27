# qBittorrent integration

## Connection

Support qBittorrent 5.2+ with its Web UI enabled, including headless installations. The administrator supplies the Web UI URL with its port. Prefer an API key and also support username and password sign-in. Test the connection and version during setup. Skip automatic discovery.

## Inspect before downloading

Inspect metadata before starting the media transfer. For a magnet, allow metadata retrieval and stop before downloading the payload. Check the file list, size and requested episode coverage. Select the wanted files before starting. Avoid samples and unrelated content.

For comparable releases, prefer an exact season pack, then individual episodes, then a whole-series pack with only the requested files selected. Explain which episodes will share a [removal unit](file-storage.md#removal-by-download).

## Paths and ownership

Use `incomplete/`, `movies/` and `shows/` under the [media directory](file-storage.md#two-storage-directories). Give qBittorrent explicit per-torrent paths with automatic torrent management disabled for that job. Keep incomplete files outside Jellyfin's library folders.

Assume all services see the same media root. Allow qBittorrent and Jellyfin to override their respective roots. Translate the same relative path under each root. Reject ambiguous mappings or paths outside the configured root before acting.

Record the managed torrent in SQLite and tag it `crabber`. The database determines ownership. If the tag appears on an unrelated torrent, remove only that tag after checking for pending submissions. Never adopt the torrent or change its files. Skip tag correction when ownership is uncertain.

## Progress

Share polling across viewers. Use the fastest applicable interval for active work. A stalled job needs only the slower check unless visible. These are initial defaults.

| Situation | Refresh |
| --- | --- |
| No active or pending work | No progress polling |
| Active downloads in the background | 30 seconds |
| Relevant view opened | Immediately |
| Downloads page visible | 1 second |
| Individual title visible | 2 seconds |
| Stalled in the background | 60 seconds |
| Client unavailable | Exponential backoff with a finite cap, reset after success |

Use [scoped reconciliation](../architecture/reconciliation.md) to act on changes. Progress updates alone do not trigger catalog searches. No external scripts are required.

## Seeding

Publish [organized hard links](file-storage.md#delivering-media-to-jellyfin) without moving, renaming or editing the files qBittorrent seeds. A client rename updates the manifest independently of the library name.

Inherit qBittorrent settings by default. Apply explicit Crabber overrides per torrent. Advanced indexer or tracker overrides take highest priority for the fields they specify. Leave global qBittorrent settings untouched.

Finishing seeding does not change the selection. Flag a client policy that deletes wanted files automatically, since repeated deletion would trigger repeated acquisition.

## Recovery

| Condition | Response |
| --- | --- |
| Progressing or briefly without peers | Wait. Reset inactivity on actual progress. |
| No magnet metadata after 5 minutes | Retry or look for another release. |
| Paused or queued | Respect the client state. Exclude this time from inactivity. |
| Client unreachable | Back off. Treat progress as unknown. |
| Disk full | Report the storage issue. |
| Missing data | Verify availability and reconcile. |
| Corrupt data | Attempt verification before replacing. |

After two hours without progress on an active download, check the client and attempt recovery. Allow 15 minutes for recovery. Give nearly complete transfers longer, but treat 24 hours without progress even at 99% as grounds to seek a replacement.

Find a suitable replacement before removing the stalled job. If none is available, retry the search after two hours and increase the delay up to 24 hours. Recheck the selection and progress before switching. Avoid failed releases only during the current acquisition, including replacement attempts. Discard that history when the acquisition ends. No permanent blacklist.

## Removal and external changes

Crabber owns the shared selection. A Delete in Crabber clears intent first. Ask qBittorrent to stop seeding and remove the managed torrent and its files. Verify removal and [notify Jellyfin](jellyfin.md#library-updates). If the client job is gone, verify file ownership before cleaning up remaining files.

| Change outside Crabber | Response |
| --- | --- |
| Pause, priority or speed limit change | Respect the change. |
| File rename | Refresh the recorded paths. |
| Torrent removed, files retained | Keep the media available. |
| Torrent and files removed | Check the managed library link first. Preserve surviving media. Reacquire only when both paths are confirmed absent and the media is still wanted. |
| Unrelated torrent added | Leave it alone, except for correcting misuse of the reserved tag. |

See the [qBittorrent Web API](https://github.com/qbittorrent/qBittorrent/wiki/WebUI-API-%28qBittorrent-5.0%29) and [API key authentication](https://github.com/qbittorrent/qBittorrent/wiki/API-Key-Authentication-%28%E2%89%A5v5.2.0%29).
