-- Publication time as epoch seconds, parsed from the source's date string at
-- ingest. The original string stays in published_at for debugging.
-- The feed index is created by a migration hook in db.rs, because very old
-- databases can reach this migration with an items table that has no user_id.
ALTER TABLE items ADD COLUMN published_at_ts INTEGER;
