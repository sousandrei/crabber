# Retention and cleanup

Administrators choose a shared policy during setup. Default to **Keep everything**. Only downloads Crabber acquired can expire.

| Policy | Watched | Unwatched |
| --- | --- | --- |
| Keep everything | Forever | Forever |
| Balanced | 7 days | 90 days |
| Save space | 24 hours | 30 days |

Start the unwatched timer when the download finishes. When Jellyfin marks the item watched, replace that timer with the watched period starting at playback completion. A shared dropdown controls whose Jellyfin history counts.

- **Anyone** (default) includes a shared TV account even when someone else requested the item.
- **Original requester** uses only the Jellyfin account that requested the item.

Keep one [shared selection](access.md). Watching an available title requires no additional request. Defer watched-based expiry when playback history is unavailable. Never automatically delete media during active playback.

## Overrides and packs

Allow a retention override on a movie, series, season or episode, including **Keep forever**. Use the most specific override, otherwise inherit the parent policy or the installation default. Clearing an override restores inheritance.

Apply the policy to each episode independently. A [whole download](file-storage.md#removal-by-download) can expire only when every item in it is eligible. For watched cleanup of a season pack, wait for the last episode's watched period to elapse. One protected episode keeps its entire pack on disk. Separately downloaded episodes can expire while future episodes remain selected.

## Scheduling

Persist expiry deadlines in SQLite. Recalculate affected deadlines on completion, watched status changes and policy changes. Restore pending work after restart. Before acting, recheck current eligibility across the download. Expiry uses the same removal path as Delete, clearing the affected selection first so reconciliation cannot reacquire it.

An infrequent [full check](../architecture/reconciliation.md#recovery) catches missed changes. [Low space](file-storage.md#space-before-submission) can prompt a user to clean up early. It never shortens a retention period automatically.
