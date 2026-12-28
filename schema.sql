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

CREATE TABLE torrent_jobs (
    hash TEXT PRIMARY KEY NOT NULL CHECK (length(hash) = 40 AND hash NOT GLOB '*[^0-9a-f]*'),
    id TEXT NOT NULL UNIQUE,
    stage TEXT NOT NULL CHECK (stage IN ('pending', 'stopped', 'managed')),
    incomplete TEXT NOT NULL UNIQUE,
    completed TEXT NOT NULL
);

CREATE TABLE torrent_files (
    hash TEXT NOT NULL REFERENCES torrent_jobs(hash) ON DELETE CASCADE,
    file_index INTEGER NOT NULL CHECK (file_index >= 0),
    path TEXT NOT NULL,
    bytes INTEGER NOT NULL CHECK (bytes >= 0),
    title_id TEXT REFERENCES titles(id),
    stamp TEXT,
    PRIMARY KEY (hash, file_index),
    UNIQUE (hash, title_id)
);

CREATE INDEX torrent_files_by_title ON torrent_files (title_id);

CREATE TABLE wanted_media (
    title_id TEXT PRIMARY KEY NOT NULL REFERENCES titles(id)
);

CREATE TABLE torrent_removals (
    playback_guard TEXT,
    job_id TEXT PRIMARY KEY NOT NULL REFERENCES torrent_jobs(id) ON DELETE CASCADE
);

CREATE TABLE torrent_recovery (
    job_id TEXT PRIMARY KEY NOT NULL REFERENCES torrent_jobs(id) ON DELETE CASCADE,
    remaining INTEGER NOT NULL CHECK (remaining >= 0),
    idle_seconds INTEGER NOT NULL CHECK (idle_seconds >= 0),
    recovered_at INTEGER CHECK (recovered_at >= 0),
    retry_at INTEGER CHECK (retry_at >= 0),
    attempts INTEGER NOT NULL CHECK (attempts >= 0),
    scarce_since INTEGER
);

CREATE TABLE nzb_jobs (
    pack_plan TEXT,
    retired_title TEXT,
    playback_guard TEXT,
    id TEXT PRIMARY KEY NOT NULL,
    client_id TEXT UNIQUE,
    state TEXT NOT NULL,
    removing INTEGER NOT NULL DEFAULT 0 CHECK (removing IN (0,1))
);

CREATE TABLE nzb_titles (
    job_id TEXT NOT NULL REFERENCES nzb_jobs(id) ON DELETE CASCADE,
    title_id TEXT NOT NULL UNIQUE REFERENCES titles(id),
    season INTEGER,
    episode INTEGER,
    output TEXT UNIQUE,
    stamp TEXT,
    PRIMARY KEY (job_id, title_id),
    CHECK ((season IS NULL) = (episode IS NULL)),
    CHECK ((output IS NULL) = (stamp IS NULL))
);

CREATE TABLE indexer_settings (
    id TEXT PRIMARY KEY NOT NULL,
    encrypted BLOB NOT NULL
);

CREATE TABLE indexer_catalog (
    id INTEGER PRIMARY KEY CHECK(id=1),
    archive BLOB NOT NULL
);

CREATE TABLE acquisitions (
    id TEXT PRIMARY KEY NOT NULL,
    request TEXT NOT NULL,
    progress TEXT NOT NULL,
    reserved INTEGER NOT NULL DEFAULT 0 CHECK(reserved >= 0)
);

CREATE TABLE acquisition_titles (
    requested_by TEXT,
    title_id TEXT PRIMARY KEY NOT NULL REFERENCES wanted_media(title_id) ON DELETE CASCADE,
    acquisition_id TEXT NOT NULL REFERENCES acquisitions(id) ON DELETE CASCADE
);

CREATE INDEX wanted_by_acquisition ON acquisition_titles(acquisition_id);

CREATE TABLE jellyfin_server (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    server_id TEXT NOT NULL,
    encrypted_account BLOB
);

CREATE TABLE jellyfin_items (
    title_id TEXT PRIMARY KEY NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
    item_id TEXT NOT NULL
);

CREATE INDEX jellyfin_by_item ON jellyfin_items(item_id);

CREATE TABLE installation (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    settings BLOB NOT NULL
);

CREATE TABLE collection_selections (
    collection_id TEXT PRIMARY KEY NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
    series_id TEXT NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
    requested_by TEXT NOT NULL,
    preferences TEXT NOT NULL
);

CREATE INDEX selections_by_series ON collection_selections(series_id);

CREATE TABLE retention_overrides (
    title_id TEXT PRIMARY KEY NOT NULL REFERENCES titles(id) ON DELETE CASCADE,
    policy TEXT NOT NULL CHECK (policy IN ('keep_everything','balanced','save_space'))
);

CREATE TABLE retention_units (
    title_id TEXT PRIMARY KEY NOT NULL REFERENCES acquisition_titles(title_id) ON DELETE CASCADE,
    torrent_id TEXT REFERENCES torrent_jobs(id) ON DELETE CASCADE,
    nzb_id TEXT REFERENCES nzb_jobs(id) ON DELETE CASCADE,
    completed_at INTEGER NOT NULL DEFAULT (unixepoch()),
    watched_at INTEGER,
    expires_at INTEGER,
    CHECK ((torrent_id IS NULL) <> (nzb_id IS NULL))
);

CREATE INDEX retention_by_torrent ON retention_units(torrent_id);
CREATE INDEX retention_by_nzb ON retention_units(nzb_id);

CREATE TABLE request_defaults (
    user_id TEXT PRIMARY KEY NOT NULL,
    preferences TEXT NOT NULL
);

CREATE TABLE access_session (
    digest BLOB PRIMARY KEY NOT NULL,
    encrypted_identity BLOB NOT NULL,
    expires_at INTEGER NOT NULL
) STRICT;

CREATE INDEX access_session_expiry ON access_session(expires_at);

CREATE TABLE library_links (
    title_id TEXT PRIMARY KEY NOT NULL REFERENCES titles(id),
    relative_path TEXT UNIQUE NOT NULL,
    identity TEXT NOT NULL,
    source_stamp TEXT NOT NULL
);
