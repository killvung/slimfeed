-- IF NOT EXISTS: databases created before migrations existed already have these tables.
CREATE TABLE IF NOT EXISTS users(
    id INTEGER PRIMARY KEY,
    username TEXT UNIQUE NOT NULL,
    pass_hash TEXT NOT NULL,
    created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS sessions(
    token_hash TEXT PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users(id),
    expires_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS user_connectors(
    user_id INTEGER NOT NULL,
    connector_id TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 0,
    config_json TEXT NOT NULL DEFAULT '{}',
    PRIMARY KEY(user_id, connector_id)
);

CREATE TABLE IF NOT EXISTS items(
    id INTEGER PRIMARY KEY,
    user_id INTEGER NOT NULL,
    source_id TEXT NOT NULL,
    external_id TEXT NOT NULL,
    title TEXT NOT NULL,
    url TEXT NOT NULL DEFAULT '',
    author TEXT,
    body TEXT,
    published_at TEXT,
    score INTEGER,
    fetched_at INTEGER NOT NULL,
    UNIQUE(user_id, source_id, external_id)
);

CREATE TABLE IF NOT EXISTS fetch_runs(
    id INTEGER PRIMARY KEY,
    user_id INTEGER NOT NULL,
    started_at INTEGER NOT NULL,
    summary TEXT NOT NULL
);
