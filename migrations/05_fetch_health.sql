-- Conditional-request validators and per-connector fetch health.
CREATE TABLE IF NOT EXISTS user_connectors(
    user_id INTEGER NOT NULL,
    connector_id TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 0,
    config_json TEXT NOT NULL DEFAULT '{}',
    PRIMARY KEY(user_id, connector_id)
);
ALTER TABLE user_connectors ADD COLUMN etag TEXT;
ALTER TABLE user_connectors ADD COLUMN last_modified TEXT;
ALTER TABLE user_connectors ADD COLUMN last_fetch_at INTEGER;
ALTER TABLE user_connectors ADD COLUMN last_success_at INTEGER;
ALTER TABLE user_connectors ADD COLUMN last_error TEXT;
ALTER TABLE user_connectors ADD COLUMN consecutive_failures INTEGER NOT NULL DEFAULT 0;
