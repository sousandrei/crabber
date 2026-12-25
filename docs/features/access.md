# Shared library and roles

Everyone uses one shared selection. Record who requested each item for attribution. Requesting a title does not give the requester exclusive control over it.

## Sign-in

Users sign in with their Jellyfin username and password. Jellyfin authenticates the user. Crabber uses the Jellyfin user ID for attribution and maps Jellyfin administrators to Admin and regular users to Viewer. Crabber enforces these roles on the server.

## Roles

| Action | Viewer | Admin |
| --- | --- | --- |
| Browse and open titles in Jellyfin | Yes | Yes |
| Request, cancel or delete managed media for everyone | Yes | Yes |
| Change service settings such as host and port | No | Yes |
| Configure download clients and other integrations | No | Yes |
| Enable or disable adult content globally | No | Yes |

Deleting an item changes the shared selection even when another person requested it. The [whole-download removal rules](file-storage.md#removal-by-download) still apply. Jellyfin controls playback access separately.

## Local development sign-in

The planned command is `cargo run --features dev-auth`. This feature replaces Jellyfin credential verification with two accounts hardcoded in the development provider. The normal sign-in form, session handling and role checks still apply.

| Username | Password | Role |
| --- | --- | --- |
| `admin` | `pass` | Admin |
| `viewer` | `pass` | Viewer |

With `dev-auth` enabled, bind to loopback only, defaulting to `127.0.0.1:2722`, and warn at startup. Reject an explicitly configured non-loopback address. Release builds must reject `dev-auth` and exclude the development provider. Without the feature, use Jellyfin even in debug builds.
