# Jellyfin integration

Jellyfin owns library availability and playback. Crabber coordinates downloads and cleanup against the [shared selection](access.md).

## Connection and sign-in

An administrator enters the Jellyfin server URL and signs in with their existing Jellyfin account. Verify administrator status, provision a dedicated API key for background work, discover libraries and sign the administrator into Crabber in the same flow. Discard the password. Keep the key on the server. An administrator can supply a key manually for deployments that configure the integration in advance.

Use the [normal Jellyfin sign-in and roles](access.md#sign-in) for subsequent logins. A missing or revoked key requires reconnection. Never send saved credentials to a replacement server without verifying its identity.

## Server and browser addresses

| Setting | Used by | Example |
| --- | --- | --- |
| `jellyfin.url` | Crabber for API calls and WebSockets | `http://jellyfin.media.svc.cluster.local:8096` |
| `jellyfin.public_url` | The user's browser for Watch links | `https://media.example.com/jellyfin` |

Default the browser address to the server address when no override is supplied. Allow an administrator to update either address without changing the library mapping for the same Jellyfin server. Preserve configured base paths. A browser on another device cannot use the server's localhost address.

## Library updates

Subscribe to Jellyfin's WebSocket library changes. Recheck the affected IDs with targeted queries. Recover missed changes after reconnecting using [scoped reconciliation](../architecture/reconciliation.md). Verify during implementation which authenticated session receives library events on supported Jellyfin versions. An API key alone may not carry the user identity required for notifications.

Match by known Jellyfin item ID within the connected server, then shared provider IDs, then a verified managed path. Use title and year only as a tentative match. A match does not establish file ownership.

After a download or removal, report the changed path as Jellyfin sees it through `POST /Library/Media/Updated`. This asks Jellyfin to check the path. Confirm the result before changing availability. Retry a failed refresh separately from [file cleanup](file-storage.md#removal-by-download).

## Existing media

Jellyfin can report a title as available even when Crabber has no download record for it. Show **Watch** and avoid a duplicate download. Leave the files and any associated download jobs unmanaged, regardless of how they arrived.

Only downloads Crabber initiated are eligible for deletion or automatic cleanup. Apply this boundary per download, even when a season contains both existing and Crabber-managed episodes.

Explicit adoption is a possible future feature. The current scope excludes importing ownership or reconstructing download history.

## Watch

Open the matched item in Jellyfin's web interface using the browser address. Keep credentials out of the link. Jellyfin handles playback and enforces the viewer's library access.
