# Developing Crabber

Read the [plan](docs/PLAN.md) and relevant specifications before implementing a change. Human contributors own decisions in `docs/`. Agents can discuss options and trade-offs, but must follow the documented decisions and wait for an explicit human instruction before changing anything in that directory.

Use [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/) for every commit, including documentation and tooling changes. Examples include `fix(storage): count pending downloads` and `docs: explain setup`.

Use the latest stable Rust with rustfmt and Clippy. The repository selects these through rustup. Run `cargo run` from the repository root to start the current binary.

Before pushing to main, run `cargo fmt --all` and [Task](https://taskfile.dev/)'s `task check`. The same four checks run on pushes to main. Optional `task coverage` uses cargo-llvm-cov and the llvm-tools-preview component. Coverage has no minimum threshold.

Keep application logic in `src/`. Extract independent clients into `crates/` as needed. Share dependency versions only when multiple crates use them. Keep Cargo.lock current.

After changing dependencies, run `task deps` locally. Install the checker with `cargo install cargo-machete --locked`. Review reported dependencies before removing them.

Test complex behavior and edge cases with `cargo test`. Use Tokio's test attribute for async code.

## RPC development

Install the [Buf CLI](https://buf.build/docs/cli/installation/) (CI uses 1.76.0) and the local Rust generators before the first build.

```sh
cargo install --locked protoc-gen-buffa protoc-gen-buffa-packaging --version 0.9.2
cargo install --locked connectrpc-codegen --version 0.10.0
```

Edit contracts under `proto/`. Run `task proto` to lint and check the bindings. Cargo runs `buf generate` when the inputs change. Commit the contracts and Buf configuration. Generated messages, service traits and clients stay in Cargo's build directory.

To browse the generated Rust, run `buf generate` from the repository root. This refreshes an ignored preview in `generated/messages/` and `generated/services/`. Cargo compiles its own copy under `OUT_DIR`, where `build.rs` writes `bindings.rs` to declare both modules.

## Database changes

Edit `schema.sql` and run `task migrate -- describe_change` with Atlas installed. Review the generated SQL and commit the schema, new migrations and `migrations/atlas.sum` together. Leave applied migrations unchanged.

Run `task db:prepare` with SQLx CLI after changing queries or migrations. It migrates the local `.sqlx-check.db` and refreshes the query metadata in `.sqlx/`. Commit that metadata for offline builds. Database tests replay the migrations in fresh temporary directories.
