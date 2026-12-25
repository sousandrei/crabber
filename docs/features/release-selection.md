# Release selection

Choose the best eligible release across torrents and Usenet. Automatic mode favors Usenet when releases are otherwise equivalent and both clients are healthy. A preference for torrents or Usenet only breaks close ties. Use the other protocol on failure when it has a suitable release.

## Request controls

Offer 720p, 1080p (default), 4K and Max. Max permits high-bitrate remuxes. The only audio choice on the request form is language, defaulting to original. Remember each user's last language and flexibility choices for their next request. These are form defaults. Changing them does not change the [shared selection](access.md) for existing titles.

Use one quality availability dropdown.

| Choice | Behavior when the target is unavailable |
| --- | --- |
| Wait for selected quality | Keep the selection pending until the target is available. |
| Accept lower quality (default) | Acquire the best available lower quality and keep it. |
| Accept lower quality and upgrade | Acquire a lower quality now and replace it when the requested quality becomes available. |

Stop looking for upgrades once the target is reached or the selection is removed. An equivalent release at the same quality does not trigger an upgrade. Administrators can adjust shared codec and audio quality preferences in the presets and restore defaults.

## Matching and ranking

1. Match the title, year and requested episode coverage. Prefer reliable identifiers where available. Check the release fits the [available space](file-storage.md#space-before-submission) without imposing preset file sizes or per-hour limits. Exclude CAM, telesync and similarly poor sources by default.
2. Compare eligible releases by target quality, audio preference, availability, source quality and codec suitability. Prefer Blu-ray and WEB-DL over WEBRip and HDTV for otherwise comparable releases.
3. Consider [torrent pack coverage](qbittorrent.md#inspect-before-downloading) and [Usenet archive constraints](usenet.md#acquisition). Preserve the whole-download removal boundary.

Release names and provider metadata are claims. [Media health](media-health.md) covers verification after download.
