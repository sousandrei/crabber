# Packaging and distribution

Ship one Crabber executable per native target. Embed the compiled frontend, Scalar reference assets, generated OpenAPI document, SQLite engine and SQL migrations. Keep the user's database, configuration and media outside the executable. Serve the UI and API from the same process.

## Release targets

| Distribution | Architectures |
| --- | --- |
| Linux | x86_64 and ARM64 |
| Windows | x86_64 |
| macOS | Apple Silicon (ARM64) |
| Docker | linux/amd64 and linux/arm64 |

Build the frontend and API artifacts from the same revision as the Rust service. Release them together so the browser client matches the running API. See [updates](../features/updates.md).

## Release pipeline

When releases begin, use Release Please to manage release preparation and tags. Defer this workflow during initial development.

On a release tag, GitHub Actions generates the Protobuf and OpenAPI artifacts, builds the frontend, runs tests and builds the four native executables. Sign the release artifacts and publish full executables and checksums to GitHub Releases. Publish signed update metadata following [The Update Framework](https://theupdateframework.io/). Publish both Linux architectures as a single multi-platform image on GitHub Container Registry (GHCR).

## Docker image

Use the smallest working runtime image. Try scratch first, then distroless, Alpine and Debian slim in that order. Copy the executable, required certificate roots and any necessary runtime files from the build stages. Check both architectures with the actual runtime dependencies before selecting the base.

Expose port 2722 and persist [application data and media](../features/file-storage.md#two-storage-directories) separately.

## External services

Connect to an existing Jellyfin server and the user's chosen download clients, qBittorrent and/or SABnzbd. FlareSolverr remains an optional external container. These services have their own installation and update lifecycles.

When [media health checks](../features/media-health.md) ship, include FFmpeg and FFprobe in the Docker image. Native installations use the tools on the system PATH. Crabber never downloads or installs them.
