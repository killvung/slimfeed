-- User-defined connector instances: extra rows pointing at a registry
-- connector (instance_of) with their own name and config. Built-in rows keep
-- instance_of NULL and connector_id equal to the registry id.
-- The CREATE guards very old databases that reach this migration without the
-- table; on any normal database it is a no-op.
CREATE TABLE IF NOT EXISTS user_connectors(
    user_id INTEGER NOT NULL,
    connector_id TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 0,
    config_json TEXT NOT NULL DEFAULT '{}',
    PRIMARY KEY(user_id, connector_id)
);
ALTER TABLE user_connectors ADD COLUMN instance_of TEXT;
ALTER TABLE user_connectors ADD COLUMN name TEXT;
