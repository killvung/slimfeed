CREATE TABLE IF NOT EXISTS user_rules(
    id INTEGER PRIMARY KEY,
    user_id INTEGER NOT NULL,
    pattern TEXT NOT NULL,
    action TEXT NOT NULL DEFAULT 'hide',
    created_at INTEGER NOT NULL
);
