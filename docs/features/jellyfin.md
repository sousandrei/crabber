# Jellyfin integration

Jellyfin owns library availability and playback. Crabber coordinates downloads and cleanup against the [shared selection](access.md).

## Connection and sign-in

Connect an existing Jellyfin administrator through [first-run setup](setup.md), or use [SignIn](../../proto/crabber/v1/access.proto) if `jellyfin.url` is already configured. Crabber discovers video libraries, creates a dedicated **hidden Jellyfin administrator** named `crabber-<id>` and signs the human administrator into Crabber. Subsequent [user sign-ins](access.md#sign-in) use individual Jellyfin accounts. Only a signed-in administrator can list the server's library folders.

The service account needs administrator access to check watch history and active playback across users for [retention and cleanup](retention.md). It also handles library queries and file notifications without a human session. Keep the account enabled. Hiding it removes it from the login screen while preserving background access.

Crabber configures access to specific video libraries and disables playback, downloading and content deletion in the account policy. Treat the credentials as administrator credentials. Crabber generates a random password and [encrypts the service credentials](configuration.md#credentials) in SQLite. It discards the human user's password. Verify the server identity before sending saved credentials and the service account identity and permissions before using the session.

### Upgrading an existing service account

If Crabber previously created a non-administrator account, sign in once with a separate Jellyfin administrator. Crabber verifies the server, stored account identity and policy before promoting that same account. It then verifies the new session and records the upgrade. A disabled account or a failed identity or policy check blocks the upgrade.

### Upgrading from API keys

Remove `jellyfin.key` from YAML or `CRABBER_JELLYFIN_KEY` from the environment. Keep the **encryption file** named `jellyfin.key` if present. The migration preserves the server identity and item mappings and discards the stored API key. Sign in once as an administrator to provision the service account. After verifying the connection, revoke any obsolete Crabber API key in Jellyfin. Migration does not revoke keys on the server.

## Server and browser addresses

| Setting | Used by | Example |
| --- | --- | --- |
| `jellyfin.url` | Crabber for API calls and WebSockets | `http://jellyfin.media.svc.cluster.local:8096` |
| `jellyfin.public_url` | The user's browser for Watch links | `https://media.example.com/jellyfin` |

Default the browser address to the server address when no override is supplied. Allow an administrator to update either address without changing the library mapping for the same Jellyfin server. Preserve configured base paths. A browser on another device cannot use the server's localhost address.

## Library updates

Crabber opens one WebSocket using the service account at startup or after setup. Signing out of Crabber has no effect on it. On a rejected session, Crabber signs in again and shares the renewed session across concurrent requests. No human sign-in is needed after a normal restart.

Recheck changed IDs over HTTP. After reconnecting, [reconcile tracked items](../architecture/reconciliation.md). If the socket is unavailable but authenticated HTTP still works, poll tracked IDs while retrying the socket with capped backoff. If the account is disabled, deleted or lacks the required access, polling cannot substitute for authorization. Treat availability as unknown and report the problem.

Match by known Jellyfin item ID within the connected server, then shared provider IDs, then a verified managed path. Use title and year only as a tentative match. A match does not establish file ownership.

Configure separate Movies and Shows libraries for [organized media](file-storage.md#delivering-media-to-jellyfin). Keep raw client folders outside the scan. Prefer read-only access for Jellyfin. Match episodes within the expected series and season, checking the verified path when needed.

After a download or removal, report the changed path as Jellyfin sees it through `POST /Library/Media/Updated`. This asks Jellyfin to check the path. Confirm the result before changing availability. Retry a failed refresh separately from [file cleanup](file-storage.md#removal-by-download).

## Existing media

Jellyfin can report a title as available even when Crabber has no download record for it. Show **Watch** and avoid a duplicate download. Leave the files and any associated download jobs unmanaged, regardless of how they arrived.

Only downloads Crabber initiated are eligible for deletion or automatic cleanup. Apply this boundary per download, even when a season contains both existing and Crabber-managed episodes.

Explicit adoption is a possible future feature. The current scope excludes importing ownership or reconstructing download history.

## Watch

Open the matched movie or top-level series in Jellyfin's web interface using the browser address. Keep credentials out of the link. Jellyfin handles playback and enforces the viewer's library access.
