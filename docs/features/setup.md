# First-run setup

Complete setup before opening Crabber for normal use. One wizard covers the entire installation. A fully configured deployment can go straight to sign-in once validation passes. If deployment settings cover only part of setup, ask for the remaining choices. Apply the same completion rules in both cases.

## Required configuration

1. Connect an existing [Jellyfin server](jellyfin.md#connection-and-sign-in). For interactive setup, verify the Jellyfin administrator and sign them in. No separate Crabber setup token is required.
2. Confirm the [media folder](file-storage.md) and its mapping to the Jellyfin libraries.
3. Choose torrents, Usenet or both. Configure one [qBittorrent](qbittorrent.md) client for torrents and one [SABnzbd](usenet.md) client for Usenet, only for the selected protocols.
4. Configure at least one compatible [indexer](indexers.md) per selected protocol.
5. Confirm the shared [retention policy](retention.md). Keep everything is the default.

Show only relevant questions. A torrent-only installation has no Usenet controls in ordinary use. Administrators can change integrations later in settings. There is no partial browsing mode while setup is incomplete.

## Validate before saving

Test proposed settings automatically. Enable Save only after the current values pass. Editing a tested field invalidates the affected checks. Enforce validation on the server as well as in the UI. On failure, identify the problem, suggest a fix and preserve the last working settings.

| Area | Checks |
| --- | --- |
| Jellyfin | Connectivity, credentials, required permissions and library discovery |
| Storage | Folder access, write permissions, available space and path mappings where verifiable |
| Download client | Connection, authentication, supported version, destination and applicable categories |
| Indexer | Connection, credentials and compatible search capabilities where available |
| Optional media verification | Check FFmpeg and FFprobe only when enabling [media health](media-health.md) |

Once setup is complete, a temporary outage leaves the installation configured. Report the affected integration as unavailable and retry. Never reopen the wizard solely because a dependency is offline.
