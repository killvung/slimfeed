use std::sync::{Mutex, MutexGuard, OnceLock};

use argon2::password_hash::{
    rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString,
};
use argon2::Argon2;
use rusqlite::{params, Connection, ErrorCode, OptionalExtension};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::connectors;
use crate::parsers::ItemDraft;

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("username taken")]
    UsernameTaken,
    #[error("{0}")]
    Invalid(String),
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
}

pub type DbResult<T> = Result<T, DbError>;

pub struct Db {
    conn: Mutex<Connection>,
}

pub struct UserConnector {
    pub connector_id: String,
    pub enabled: bool,
    pub config: Value,
}
pub struct ItemRow {
    pub source_id: String,
    pub external_id: String,
    pub title: String,
    pub url: String,
    pub author: Option<String>,
    pub body: Option<String>,
    pub published_at: Option<String>,
}

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}
pub fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

fn hash_password(password: &str) -> Result<String, String> {
    let salt = SaltString::generate(&mut OsRng);
    Ok(Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| e.to_string())?
        .to_string())
}

fn verify_password(hash: &str, password: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|parsed| {
        Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok()
    })
}

/// Verified against for unknown usernames so they take as long as a wrong password.
fn dummy_hash() -> &'static str {
    static HASH: OnceLock<String> = OnceLock::new();
    HASH.get_or_init(|| hash_password("dummy-password").unwrap_or_default())
}

fn is_unique_violation(e: &rusqlite::Error) -> bool {
    matches!(e, rusqlite::Error::SqliteFailure(f, _) if f.code == ErrorCode::ConstraintViolation)
}

impl Db {
    pub fn open(path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let conn = Connection::open(path)?;
        // items is a cache: pre-user_id schemas are dropped rather than migrated.
        let item_cols: Vec<String> = conn
            .prepare("SELECT name FROM pragma_table_info('items')")?
            .query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        if !item_cols.is_empty() && !item_cols.iter().any(|c| c == "user_id") {
            conn.execute_batch("DROP TABLE items")?;
        }
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS users(id INTEGER PRIMARY KEY, username TEXT UNIQUE NOT NULL, pass_hash TEXT NOT NULL, created_at INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS sessions(token_hash TEXT PRIMARY KEY, user_id INTEGER NOT NULL REFERENCES users(id), expires_at INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS user_connectors(user_id INTEGER NOT NULL, connector_id TEXT NOT NULL, enabled INTEGER NOT NULL DEFAULT 0, config_json TEXT NOT NULL DEFAULT '{}', PRIMARY KEY(user_id, connector_id));
             CREATE TABLE IF NOT EXISTS items(id INTEGER PRIMARY KEY, user_id INTEGER NOT NULL, source_id TEXT NOT NULL, external_id TEXT NOT NULL, title TEXT NOT NULL, url TEXT NOT NULL DEFAULT '', author TEXT, body TEXT, published_at TEXT, score INTEGER, fetched_at INTEGER NOT NULL, UNIQUE(user_id, source_id, external_id));
             CREATE TABLE IF NOT EXISTS fetch_runs(id INTEGER PRIMARY KEY, user_id INTEGER NOT NULL, started_at INTEGER NOT NULL, summary TEXT NOT NULL);"
        )?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn conn(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Blocking (Argon2): call from `spawn_blocking`.
    pub fn create_user(&self, username: &str, password: &str) -> DbResult<i64> {
        if username.trim().is_empty() || password.len() < 6 {
            return Err(DbError::Invalid(
                "username required, password >= 6 chars".into(),
            ));
        }
        let hash = hash_password(password).map_err(DbError::Invalid)?;
        let conn = self.conn();
        conn.execute(
            "INSERT INTO users(username, pass_hash, created_at) VALUES(?1,?2,?3)",
            params![username, hash, now()],
        )
        .map_err(|e| {
            if is_unique_violation(&e) {
                DbError::UsernameTaken
            } else {
                e.into()
            }
        })?;
        let id = conn.last_insert_rowid();
        for def in connectors::all() {
            conn.execute(
                "INSERT INTO user_connectors(user_id, connector_id, enabled, config_json) VALUES(?1,?2,?3,?4)",
                params![id, def.id, def.default_enabled as i64, def.default_config.to_string()],
            )?;
        }
        Ok(id)
    }

    /// Blocking (Argon2): call from `spawn_blocking`.
    pub fn verify_user(&self, username: &str, password: &str) -> DbResult<Option<i64>> {
        let row: Option<(i64, String)> = self
            .conn()
            .query_row(
                "SELECT id, pass_hash FROM users WHERE username=?1",
                params![username],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        Ok(match row {
            Some((id, hash)) => verify_password(&hash, password).then_some(id),
            None => {
                verify_password(dummy_hash(), password);
                None
            }
        })
    }

    pub fn username(&self, user_id: i64) -> DbResult<Option<String>> {
        Ok(self
            .conn()
            .query_row(
                "SELECT username FROM users WHERE id=?1",
                params![user_id],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn create_session(&self, user_id: i64) -> DbResult<String> {
        use rand::RngCore;
        let mut buf = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut buf);
        let token = hex::encode(buf);
        let conn = self.conn();
        conn.execute("DELETE FROM sessions WHERE expires_at<?1", params![now()])?;
        conn.execute(
            "INSERT INTO sessions(token_hash, user_id, expires_at) VALUES(?1,?2,?3)",
            params![hash_token(&token), user_id, now() + 7 * 86400],
        )?;
        Ok(token)
    }

    pub fn user_from_token(&self, token: &str) -> DbResult<Option<i64>> {
        Ok(self
            .conn()
            .query_row(
                "SELECT user_id FROM sessions WHERE token_hash=?1 AND expires_at>=?2",
                params![hash_token(token), now()],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn delete_session(&self, token: &str) -> DbResult<()> {
        self.conn().execute(
            "DELETE FROM sessions WHERE token_hash=?1",
            params![hash_token(token)],
        )?;
        Ok(())
    }

    /// Ensure rows exist for every registry connector (covers pre-registry rows).
    pub fn user_connectors(&self, user_id: i64) -> DbResult<Vec<UserConnector>> {
        let conn = self.conn();
        for def in connectors::all() {
            conn.execute(
                "INSERT OR IGNORE INTO user_connectors(user_id, connector_id, enabled, config_json) VALUES(?1,?2,?3,?4)",
                params![
                    user_id,
                    def.id,
                    def.default_enabled as i64,
                    def.default_config.to_string()
                ],
            )?;
        }
        let mut stmt = conn.prepare(
            "SELECT connector_id, enabled, config_json FROM user_connectors WHERE user_id=?1 ORDER BY connector_id",
        )?;
        let rows = stmt.query_map(params![user_id], |r| {
            let cfg: String = r.get(2)?;
            Ok(UserConnector {
                connector_id: r.get(0)?,
                enabled: r.get::<_, i64>(1)? != 0,
                config: serde_json::from_str(&cfg).unwrap_or(Value::Object(Default::default())),
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn set_enabled(&self, user_id: i64, connector_id: &str, enabled: bool) -> DbResult<()> {
        self.conn().execute(
            "UPDATE user_connectors SET enabled=?1 WHERE user_id=?2 AND connector_id=?3",
            params![enabled as i64, user_id, connector_id],
        )?;
        Ok(())
    }

    /// Items fetched under the previous config are dropped when it changes.
    pub fn set_config(&self, user_id: i64, connector_id: &str, config: Value) -> DbResult<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let changed = tx.execute(
            "UPDATE user_connectors SET config_json=?1 WHERE user_id=?2 AND connector_id=?3 AND config_json<>?1",
            params![config.to_string(), user_id, connector_id],
        )?;
        if changed > 0 {
            tx.execute(
                "DELETE FROM items WHERE user_id=?1 AND source_id=?2",
                params![user_id, connector_id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn upsert_items(
        &self,
        user_id: i64,
        source_id: &str,
        items: &[ItemDraft],
    ) -> DbResult<usize> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let mut n = 0;
        for it in items {
            if it.external_id.is_empty() && it.url.is_empty() {
                continue;
            }
            let ext = if it.external_id.is_empty() {
                it.url.clone()
            } else {
                it.external_id.clone()
            };
            tx.execute("INSERT INTO items(user_id, source_id, external_id, title, url, author, body, published_at, score, fetched_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
                ON CONFLICT(user_id, source_id, external_id) DO UPDATE SET title=excluded.title, url=excluded.url, author=excluded.author, body=excluded.body, published_at=excluded.published_at, score=excluded.score, fetched_at=excluded.fetched_at",
                params![
                    user_id,
                    source_id,
                    ext,
                    it.title.chars().take(500).collect::<String>(),
                    it.url,
                    it.author,
                    it.body.as_ref().map(|b| b.chars().take(2000).collect::<String>()),
                    it.published_at,
                    it.score,
                    now()
                ],
            )?;
            n += 1;
        }
        tx.commit()?;
        Ok(n)
    }

    pub fn feed_for_user(&self, user_id: i64, limit: usize) -> DbResult<Vec<ItemRow>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(
            "SELECT i.source_id, i.external_id, i.title, i.url, i.author, i.body, i.published_at FROM items i
             JOIN user_connectors uc ON uc.user_id = i.user_id AND uc.connector_id = i.source_id AND uc.enabled=1
             WHERE i.user_id=?1
             ORDER BY i.fetched_at DESC, i.id DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![user_id, limit as i64], |r| {
            Ok(ItemRow {
                source_id: r.get(0)?,
                external_id: r.get(1)?,
                title: r.get(2)?,
                url: r.get(3)?,
                author: r.get(4)?,
                body: r.get(5)?,
                published_at: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn record_fetch(&self, user_id: i64, summary: &str) -> DbResult<()> {
        self.conn().execute(
            "INSERT INTO fetch_runs(user_id, started_at, summary) VALUES(?1,?2,?3)",
            params![user_id, now(), summary],
        )?;
        Ok(())
    }

    pub fn counts(&self) -> DbResult<(i64, i64)> {
        let conn = self.conn();
        let items: i64 = conn.query_row("SELECT COUNT(*) FROM items", [], |r| r.get(0))?;
        let users: i64 = conn.query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))?;
        Ok((items, users))
    }
}
