-- Reading state and discussion links. canonical_url is filled at ingest for
-- deterministic cross-source dedupe.
ALTER TABLE items ADD COLUMN read_at INTEGER;
ALTER TABLE items ADD COLUMN saved_at INTEGER;
ALTER TABLE items ADD COLUMN hidden_at INTEGER;
ALTER TABLE items ADD COLUMN discussion_url TEXT;
ALTER TABLE items ADD COLUMN canonical_url TEXT;
