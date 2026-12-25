# Application updates

Show the available release and the installed version in the UI. The [distribution](../architecture/distribution.md) determines the action.

## Native installation

An administrator selects **Update and restart**. Crabber retrieves the release for the current OS and architecture, updates the application and restarts the Crabber process. The UI reconnects and shows the running version. Preserve configuration, the database and media.

Download the full executable every time. The embedded UI and API documentation update with it. Reconsider delta updates only if a release executable exceeds 50 MB. Crossing that threshold prompts a review.

Verify signed update metadata and the downloaded executable following [The Update Framework](https://theupdateframework.io/) before replacing anything. If verification fails, keep the current process running and report the failure. After verification, stop work gracefully, replace the executable, restart Crabber and check that the new version is healthy.

## Docker

Show **New version available** and direct the administrator to update the image through their deployment tools. Never replace the executable inside a running container. The new image brings the matching application and embedded assets.
