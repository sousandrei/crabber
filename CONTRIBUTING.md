# Developing Crabber

Read the [plan](docs/PLAN.md) and relevant specifications before implementing a change. Human contributors own decisions in `docs/`. Agents can discuss options and trade-offs, but must follow the documented decisions and wait for an explicit human instruction before changing anything in that directory.

Use [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/) for every commit, including documentation and tooling changes. Examples include `fix(storage): count pending downloads` and `docs: explain setup`.

Use the latest stable Rust with rustfmt and Clippy. The repository selects these through rustup. Run `cargo run` from the repository root to start the current binary.

Before pushing to main, run `cargo fmt --all` and [Task](https://taskfile.dev/)'s `task check`. The same four checks run on pushes to main. Optional `task coverage` uses cargo-llvm-cov and the llvm-tools-preview component. Coverage has no minimum threshold.

Keep application logic in `src/`. Extract independent clients into `crates/` as needed. Share dependency versions only when multiple crates use them. Keep Cargo.lock current.

After changing dependencies, run `task deps` locally. Install the checker with `cargo install cargo-machete --locked`. Review reported dependencies before removing them.

Test complex behavior and edge cases with `cargo test`. Use Tokio's test attribute for async code.

## RPC development

Install the [Buf CLI](https://buf.build/docs/cli/installation/) (CI uses 1.76.0), [protoc-gen-connect-openapi 0.31.0](https://github.com/connectrpc/protoc-gen-connect-openapi/releases/tag/v0.31.0) and the local Rust generators on your PATH before the first build.

```sh
cargo install --locked protoc-gen-buffa protoc-gen-buffa-packaging --version 0.9.2
cargo install --locked connectrpc-codegen --version 0.10.0
```

Edit contracts under `proto/`. Run `task proto` to lint and check the bindings. Cargo runs `buf generate` on the first build and when the inputs change. Rust compiles the messages in `generated/messages/` and the service traits and clients in `generated/services/` directly. Both directories are Git-ignored. Commit the contracts and Buf configuration.

The same command generates `generated/openapi/openapi.json` from the RPC contracts and the API metadata in `openapi.yaml`. Describe methods and fields in the Protobuf sources.

## Database changes

Edit `schema.sql` and run `task migrate -- describe_change` with Atlas installed. Review the generated SQL and commit the schema, new migrations and `migrations/atlas.sum` together. Leave applied migrations unchanged.

Run `task db:prepare` with SQLx CLI after changing queries or migrations. It migrates the local `.sqlx-check.db` and refreshes the query metadata in `.sqlx/`. Commit that metadata for offline builds. Database tests replay the migrations in fresh temporary directories.

## Local integration preview

Run `bun install --frozen-lockfile` in `web/` once. From the repository root, run `task dev` with Docker Compose, Task, Bun and the Buf plugins above installed. The task generates bindings on the host, builds the Linux API and starts the services. React runs locally on [port 3001](http://127.0.0.1:3001/) with hot reload. The API listens on [port 12722](http://127.0.0.1:12722/docs) on the host.

Use these addresses **in the wizard**. Only the public Jellyfin URL needs to resolve from your browser.

| Service | Address for Crabber | Browser address | Local credentials |
| --- | --- | --- | --- |
| Jellyfin | `http://jellyfin:8096` | `http://127.0.0.1:18096` | `admin` / `crabber123` |
| qBittorrent | `http://qbittorrent:18080` | `http://127.0.0.1:18080` | Username and password, `admin` / `crabber123` |
| SABnzbd | `http://sabnzbd:8080` | `http://127.0.0.1:18081` | API key `crabber123` |

Enter `/media` for storage and `/media/usenet` for completed NZBs. Leave the optional folder mappings blank. Every container sees the same paths. Jellyfin scans `/media/library/movies` and `/media/library/shows`. The download folders and library must share a filesystem that supports hard links. The files are in `.local/media` on the host. On Linux, set `LOCAL_UID` and `LOCAL_GID` before first startup if your user or group differs from 1000.

Keep the stack on loopback. Existing installations retain their passwords. The ignored `.local/accounts.json` contains service credentials, including qBittorrent’s generated API key. Only the optional `CRABBER_TMDB_KEY` is forwarded from your Crabber configuration. Choose one matching indexer per enabled protocol. SABnzbd has no live news server. Avoid initiating downloads during setup checks.

- `task test:series` checks recurring season requests, episode removal, release dates and whole-pack deletion. It runs the catalog tests and uses disposable qBittorrent and SABnzbd containers with synthetic files. Requires Docker Compose and Bun. No provider credentials are needed.
- `task dev:lifecycle` exercises both setup paths, a restart, Download, Watch and Delete through Connect RPC. It uses disposable Docker volumes and an internal network. Two qBittorrent instances exchange an FFmpeg test pattern through a private torrent. The task compares peak allocated media bytes with the video size, verifies the Jellyfin item and checks cleanup. It requires Docker Compose with `!override` support. No live credentials are needed.
- `task dev:check` checks the web proxy, service network, folders and both qBittorrent login methods without signing into Crabber or starting downloads.
- `task dev:up` builds and starts the containers. Run again after Rust changes. Inspect failures with `docker compose logs configure crabber`.
- `task dev:preview` starts only the React server. Ctrl+C stops it. `task dev:down` stops Compose and retains the database and service volumes.
- For native debugging, stop the container with `docker compose stop crabber` and run `task dev:api`. This uses a separate database in `.local/crabber.db`, the browser addresses above and absolute host paths mapped to the container folders. Stop the native API before resuming the Docker backend. Both modes share media files, so only use one database to manage a given download.

Format and lint development scripts with `web/node_modules/.bin/biome check --config-path=web/biome.json --write dev`.
