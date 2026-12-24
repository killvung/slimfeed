-- Guard for very old databases reaching this migration without the table.
CREATE TABLE IF NOT EXISTS users(
    id INTEGER PRIMARY KEY,
    username TEXT UNIQUE NOT NULL,
    pass_hash TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
ALTER TABLE users ADD COLUMN api_token_hash TEXT;
