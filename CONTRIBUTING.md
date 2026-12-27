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

Install Docker Compose v2 with `docker compose wait` support, Bun, Buf and Task alongside the Rust toolchain. Run `bun install --frozen-lockfile` in `web/` once. From the repository root, run `task dev` and open [Crabber](http://127.0.0.1:3001/). Rust and Rsbuild run locally. Compose provisions the three services and leaves Crabber’s setup wizard to you.

Fresh Compose installations use `admin` / `crabber123` for Jellyfin and qBittorrent. SABnzbd uses `crabber123` as its API key. qBittorrent issues its own optional API key. Keep this development stack on loopback. Open the ignored `.local/accounts.json` for the local service credentials. Keep this file private. Use the absolute media folder printed at startup wherever Crabber asks for a local path.

| Wizard connection | Address | Credentials | Folder inside the container |
| --- | --- | --- | --- |
| Jellyfin | `http://127.0.0.1:18096` | Jellyfin administrator | `/media` |
| qBittorrent | `http://127.0.0.1:18080` | Choose username and password | `/media` |
| SABnzbd | `http://127.0.0.1:18081` | SABnzbd API key | `/media/usenet` |

For SABnzbd, use the absolute path to `.local/media/usenet` as the local completed folder. Jellyfin reads movies, shows and completed Usenet files. On Linux, set `LOCAL_UID` and `LOCAL_GID` if your user or group differs from 1000.

Select a matching indexer for each enabled protocol in the wizard. The preview keeps only the optional `CRABBER_TMDB_KEY` from existing Crabber environment overrides. SABnzbd has no live news server. NZBGeek is an indexer and cannot supply that connection. The clients are real. Avoid submitting requests against live sources during setup checks.

- Run `task dev:check` in a second terminal to check the web proxy, setup API and service connections without signing into Crabber or starting downloads.
- Stop the native processes with Ctrl+C. Use `task dev:down` to stop Compose. The database, credentials, libraries and service settings persist.
- Run `task dev:up` for services alone. It runs Compose, waits for provisioning and exports the credentials. Use `task dev:preview` to restart just the native processes.
- Run `docker compose logs configure` to inspect provisioning failures. Format and lint development scripts with `web/node_modules/.bin/biome check --config-path=web/biome.json --write dev`.
