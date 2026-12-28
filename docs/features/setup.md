# First-run setup

Complete setup before opening Crabber for normal use. One wizard covers the entire installation. A fully configured deployment can go straight to sign-in once validation passes. If deployment settings cover only part of setup, ask for the remaining choices. Apply the same completion rules in both cases.

## Required configuration

1. Connect an existing [Jellyfin server](jellyfin.md#connection-and-sign-in). Even with a preconfigured URL, the first administrator signs in once to discover libraries and provision the hidden service account. Subsequent starts reuse that account. No separate Crabber setup token is required.
2. Confirm the [media folder](file-storage.md) and its mapping to the Jellyfin libraries.
3. Optionally enable torrents, Usenet or both. Configure one [qBittorrent](qbittorrent.md) client for torrents and one [SABnzbd](usenet.md) client for Usenet, only for the selected protocols.
4. Configure at least one compatible [indexer](indexers.md) per selected protocol.
5. Confirm the shared [retention policy](retention.md). Keep everything is the default.

Show only relevant questions. A torrent-only installation has no Usenet controls in ordinary use. Administrators can change integrations later in settings. Complete setup before browsing. With no client configured, users can browse and open existing Jellyfin titles. Hide download actions until a client and its indexer are configured.

## Validate before saving

Test proposed settings automatically. Enable Save only after the current values pass. Editing a tested field invalidates the affected checks. Enforce validation on the server as well as in the UI. On failure, identify the problem, suggest a fix and preserve the last working settings.

| Area | Checks |
| --- | --- |
| Jellyfin | Server identity, administrator access for setup, library discovery and the [hidden administrator account's identity and policy](jellyfin.md#connection-and-sign-in) |
| Storage | Folder access, write permissions, available space and path mappings where verifiable |
| Download client | Connection, authentication, supported version, destination and applicable categories |
| Indexer | Connection, credentials and compatible search capabilities where available |
| Optional media verification | Check FFmpeg and FFprobe only when enabling [media health](media-health.md) |

Check that Jellyfin maps Movies to `library/movies` and Shows to `library/shows` under the shared media root. Test actual hard-link creation with temporary files from each enabled client destination to its corresponding library folders. Clean up the probes. If linking fails, explain which folders must share a writable filesystem with hard-link support.

Once setup is complete, a temporary outage leaves the installation configured. Report the affected integration as unavailable and retry. Never reopen the wizard solely because a dependency is offline.
