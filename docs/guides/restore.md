# Restore a Crabber database

Use this procedure for a damaged database. For a disconnected disk or NAS, restore access to the original storage first. A database restore cannot recover media files.

1. **Stop Crabber.** Stop every instance using the database and suspend automatic restarts. Confirm the application data directory is mounted correctly. Docker uses `/config` by default.
2. **Preserve the current state.** Make a separate copy of the entire application data directory, including the database and any `-wal`, `-shm` or `-journal` files. Keep them together. [SQLite's write-ahead log](https://www.sqlite.org/wal.html#the_wal_file) can contain committed changes.
3. **Choose a snapshot.** Use the newest known-good backup from before the damage. For a failed upgrade, use the pre-migration snapshot with the last working Crabber release. Locate the [encryption files](../features/configuration.md#credentials) for the integrations in that snapshot, including `jellyfin.key` and `indexers.key` where applicable. The database alone cannot decrypt integration credentials.
4. **Check a working copy.** Extract the snapshot if compressed. If the SQLite CLI is available, run `sqlite3 -readonly "restored.db" "PRAGMA integrity_check;"` against the extracted copy, substituting its filename. Expect `ok`. If it reports corruption, try an earlier snapshot. See [SQLite integrity checks](https://www.sqlite.org/pragma.html#pragma_integrity_check).
5. **Replace the database while stopped.** Set aside the old database and its sidecar files as a group. Put a copy of the verified snapshot at the configured database path using the original filename and permissions. Never pair it with the old sidecars. Restore each matching key at its configured path.
6. **Restart and verify.** Confirm the media mount and client connections before resuming work. Start one instance and check sign-in, library availability, active downloads and pending cleanup. A snapshot restores selections and retention settings as of its creation. Review changes made since then before relying on automatic cleanup.

Keep the preserved files until recovery is confirmed. If verification fails, stop Crabber before trying another snapshot.
