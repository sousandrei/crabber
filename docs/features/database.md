# Database

Crabber tracks one [shared selection](access.md), who requested each item, download state and the relationship between titles and [managed files](file-storage.md). Cached discovery metadata helps users find titles. Jellyfin remains authoritative for library membership and playback.

## Selection and downloads

Store the [current selection](../PLAN.md#what-the-user-wants) once per media unit, independently of job status and collection membership. Completing a download leaves the selection unchanged.

Persist the intent to select future additions separately from the individual selections. Retain enough membership history to distinguish newly discovered units from known ones after restarts and cache expiry. Apply that intent only to new units. This keeps deleted episodes unselected without an exclusion list, a monitoring flag or a separate request lifecycle.

One season selection can result in a pack or several jobs. Track each job's client identifier, covered titles and managed output files so Crabber can show exactly what removing it affects.

## External identifiers

Store external identifiers in a separate table linked to the [Crabber UUIDv7](metadata.md#identity-and-matching). Each mapping records the identifier system, media type and external value. One Crabber record can have multiple mappings. Keep them when cached metadata expires.

## Module boundary

The database module owns connections, queries and migrations. Other modules call its functions and keep business logic separate from database access.

## SQLite and SQLx

Use embedded SQLite with SQLx. Write queries in SQL and expose them through typed Rust functions in the database module. SQLx checks queries and embeds versioned SQL migrations for the application to apply at startup.

For development checks, apply migrations to an empty temporary SQLite database and compile checked query macros against that schema. SQLx offline metadata supports compilation without the live development database. It cannot verify that the migrations execute successfully.

## Schema changes

Start with Atlas as a development tool for generating migrations only. Edit the desired SQLite schema in `schema.sql`, then run this command from the project root with a descriptive migration name.

```sh
atlas migrate diff add_description --to file://schema.sql --dev-url "sqlite://file?mode=memory"
```

Atlas replays the migration history in memory, compares it with the desired schema and writes the difference to `migrations/`. Review the SQL before shipping, especially for renames, dropped columns and data transformations. Keep the migration history and `atlas.sum` alongside the schema.

SQLx alone applies migrations to user databases. Atlas is unnecessary at runtime. If we drop Atlas later, keep the existing SQL files and continue with SQLx migrations.

## Backup and recovery

Create a consistent SQLite snapshot daily and keep seven days of daily backups. Always back up an existing database before applying pending migrations, including on Docker upgrades. Preserve the backup if migration fails and stop normal startup. If the backup fails, leave the original database untouched and postpone migration.

Support manual backups. Use the [SQLite Online Backup API](https://www.sqlite.org/backup.html). Keep the [encryption key](configuration.md#credentials) separate. Database backups exclude media and external configuration. Follow the [manual restore guide](../guides/restore.md) for recovery.
