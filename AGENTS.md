# Working on Crabber

## Documentation authority

Read and follow the relevant [plan](docs/PLAN.md), feature specifications and architecture documents before implementing changes. Only a human user can decide what belongs in `docs/`. Never add, edit, rename, move or delete anything there unless a user has explicitly decided on the change and instructed you to make it.

If requirements conflict, a decision is missing or a different approach seems better, explain the trade-offs and wait for the user's decision before changing the affected behavior. Never rewrite a specification to match an implementation. Permission to implement a feature or commit code does not grant permission to change its documentation.

## Development

- Use the Impeccable skill when building or refining every frontend component.
- Build shared controls on the matching Base UI primitive when available. Otherwise use the most appropriate native HTML element. Prefer native semantics and add ARIA only where needed. Check readable labels, WCAG 2.2 AA contrast in both themes, keyboard and touch operation, visible focus and reduced motion.
- Read [CONTRIBUTING.md](CONTRIBUTING.md). Keep changes scoped to the requested behavior.
- Use Conventional Commits. Split work into small, incremental commits, each covering one independently reviewable change. Keep related tests and dependency updates with the code they support. Verify each commit builds and passes its checks.
- Always add dependencies with `cargo add` and the required feature flags. Let Cargo resolve the latest compatible versions. Never type dependency versions from memory. Run `task deps` when changing dependencies.
- After running `cargo add`, place each dependency in the appropriate group in `Cargo.toml`. Keep Crabber crates together first, group external dependencies by purpose, and separate groups with blank lines. Use short comments to label groups in longer lists.
- Keep orchestration in `src/`. Prefer direct calls. Publish events only for existing consumers.
- Keep each file focused on one responsibility or a few closely related ones. As a module grows, split it into smaller files along clear responsibility boundaries when that makes the code easier to navigate or change.
- Group closely related statements together. Use a blank line between distinct steps so readers can follow the flow. Extract a focused helper when a function grows hard to scan.
- Use typed errors when callers need to recover. Reserve anyhow for top-level context.
- In handwritten code, fix formatting and lint issues at the source. Avoid formatting skips, lint suppressions and blanket exceptions. If an exception is necessary, document the concrete reason next to it, limit it to the smallest scope and prefer `#[expect(...)]` for specific lints so stale exceptions are caught.
- Generated code may use `#[rustfmt::skip]` and group-level Clippy allowances on the generated module declarations. Keep handwritten handlers and surrounding modules fully checked.
- Edit Protobuf sources and regenerate with Buf. Keep generated bindings out of Git. Generate SQL migrations with Atlas from the desired schema and review the resulting SQL.
- Before pushing, run `cargo fmt --all` and `task check`. Fix warnings and report any checks you could not run.
