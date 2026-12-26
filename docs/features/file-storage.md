# File storage

## Two storage directories

| Purpose | Docker path | Contents |
| --- | --- | --- |
| Crabber application data | `/config` | SQLite database, settings and any discovery cache |
| Shared media | `/data` | Downloads and completed files accessible to the download clients and Jellyfin |

Native installations use the same logical separation. Crabber can cache title information for discovery. Jellyfin owns the media library, library metadata and playback. Crabber does not maintain a second library or serve video.

## Delivering media to Jellyfin

Crabber gives the download client a destination folder. Jellyfin reads the completed files there. Aim to keep peak disk usage close to the size of the media, with room for some overhead.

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
