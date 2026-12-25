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

CREATE TABLE titles (
    id TEXT PRIMARY KEY NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('movie', 'episode', 'special', 'scene', 'series', 'season', 'movie_franchise', 'specials')),
    audience TEXT NOT NULL CHECK (audience IN ('general', 'adult', 'unknown')),
    anime BOOLEAN NOT NULL
);

CREATE TABLE title_metadata (
    title_id TEXT PRIMARY KEY NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    original_title TEXT,
    original_language TEXT,
    synopsis TEXT,
    year INTEGER,
    runtime_seconds INTEGER CHECK (runtime_seconds BETWEEN 0 AND 4294967295),
    rating REAL,
    poster TEXT,
    background TEXT,
    theatrical DATE,
    digital DATE,
    physical DATE,
    aired DATE,
    released DATE
);

CREATE TABLE external_ids (
    title_id TEXT NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
    system TEXT NOT NULL CHECK (length(trim(system)) > 0),
    value TEXT NOT NULL CHECK (length(trim(value)) > 0),
    is_primary BOOLEAN NOT NULL DEFAULT FALSE,
    PRIMARY KEY (title_id, system, value)
);

CREATE INDEX external_ids_lookup ON external_ids (system, value, title_id);

CREATE TABLE discovery_cache (
    scope TEXT PRIMARY KEY NOT NULL,
    refreshed_at INTEGER NOT NULL,
    results TEXT NOT NULL
);

CREATE TABLE memberships (
    parent_id TEXT NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
    member_id TEXT NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
    position INTEGER CHECK (position BETWEEN 0 AND 4294967295),
    PRIMARY KEY (parent_id, member_id),
    CHECK (parent_id <> member_id)
);

CREATE INDEX memberships_order ON memberships (parent_id, position, member_id);
CREATE INDEX memberships_by_member ON memberships (member_id);
