# File storage

## Two storage directories

| Purpose | Docker path | Contents |
| --- | --- | --- |
| Crabber application data | `/config` | SQLite database, settings and any discovery cache |
| Shared media | `/data` | Downloads and completed files accessible to the download clients and Jellyfin |

Native installations use the same logical separation. Crabber can cache title information for discovery. Jellyfin owns the media library, library metadata and playback. Crabber does not maintain a second library or serve video.

## Delivering media to Jellyfin

After verification, create a hard link for each selected video. The client and library names share one file. Use the same approach for torrents and Usenet. Keep peak disk use close to the media size, allowing for metadata, unpacking and verified replacements.

| Path relative to the shared media folder | Purpose |
| --- | --- |
| `movies/` and `shows/` | qBittorrent's original files |
| `usenet/` | Default SABnzbd completed folder in Compose |
| `library/movies/Title (Year)/Title (Year).mkv` | Jellyfin Movies |
| `library/shows/Title (Year)/Season 01/Title (Year) S01E02.mkv` | Jellyfin Shows |

Preserve the video extension and omit unknown years. Keep the download client's names and paths intact. Never edit video contents in place through either name because changes affect both. Keep sidecar metadata separate. Require [hard-link support](setup.md#validate-before-saving) between the actual folders. Never silently copy files or substitute symbolic links.

Record the library path and file identity alongside the verified download manifest. Reconcile only the affected media. A missing path is meaningful only on available storage.

| Observation for wanted media | Action |
| --- | --- |
| Library name missing, verified original present | Recreate the library link and notify Jellyfin. |
| Original missing, verified library file present | Preserve playback and restore the client path from the surviving file. Respect the client's current ownership and seeding state. |
| Both names missing | Confirm absence with the client and reacquire wanted media. Respect pack boundaries and existing transfers. |
| Unexpected identity or unavailable storage | Preserve the files and report the problem. Never overwrite or remove a replacement. |

During confirmed deletion, remove both managed names and retry failed cleanup independently. Disk space is released only after the last link and any open handles are gone.

## Space before submission

Before handing a release to a client, compare its estimated space requirement with free space in the destination folder, less outstanding space commitments. Count only space that active jobs still need and that the filesystem has not already allocated. Check and reserve together so simultaneous requests cannot claim the same space. Update estimates as jobs progress and release reservations on completion, cancellation or failure. Reconcile outstanding reservations with client state after restart.

For Usenet, the release size can underestimate [temporary space during SABnzbd unpacking](usenet.md#temporary-space-during-unpacking) when the archive and extracted files share a volume.

If no suitable release fits, hold the download before submission. Show required and available space and offer **Review cleanup**. A 20 GB download with 5 GB available needs at least 15 GB more. Low space alone never authorizes deletion.

Offer watched downloads for early removal, even if their [retention period](retention.md) has time left. Show the affected titles and estimated space recovered. Respect protected items and whole packs. Delete only what the user confirms through the normal removal path. Recheck actual space before submitting the waiting download.

## Removal by download

Remove the affected titles from the selection before cleanup. If cleanup fails, retry cleanup only. A late download completion cannot restore the selection.

The smallest removable unit is one managed torrent or one NZB job, including its unpacked output. The same rule applies to cancellation, manual deletion and expiry. Stop seeding when removing a torrent. Never delete a shared parent directory merely because one job wrote files there.

| How a season arrived | What can be removed |
| --- | --- |
| One job per episode | Any episode independently, or all the jobs together |
| One season pack | The whole season together |
| One pack spanning multiple seasons | The whole pack together |

Show the affected titles before removal. Never silently expand a request to delete an episode into deleting a pack. If automatic cleanup would affect content the user wants to keep, leave the job intact.

Only remove files owned by the job. A Jellyfin listing alone does not establish ownership. For NZBs, retain the final file mapping even if the client clears its history.
