CREATE TABLE shared_settings (
    name TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
);

CREATE TABLE scheduled_jobs (
    revision INTEGER PRIMARY KEY AUTOINCREMENT,
    kind TEXT NOT NULL,
    scope TEXT NOT NULL,
    scheduled_at INTEGER NOT NULL,
    next_run INTEGER NOT NULL,
    interval_seconds INTEGER CHECK (interval_seconds > 0),
    failures INTEGER NOT NULL DEFAULT 0,
    UNIQUE (kind, scope)
);

CREATE INDEX scheduled_jobs_due ON scheduled_jobs (next_run, revision);
