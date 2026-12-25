# Working on Crabber

- Read [CONTRIBUTING.md](CONTRIBUTING.md). Keep changes scoped to the requested behavior.
- Use Conventional Commits for every commit. Run `task deps` when changing dependencies.
- Keep orchestration in `src/`. Prefer direct calls. Publish events only for existing consumers.
- Use typed errors when callers need to recover. Reserve anyhow for top-level context.
- Edit Protobuf sources and regenerate with Buf. Keep generated bindings out of Git. Generate SQL migrations with Atlas from the desired schema and review the resulting SQL.
- Before pushing, run `cargo fmt --all` and `task check`. Fix warnings and report any checks you could not run.
