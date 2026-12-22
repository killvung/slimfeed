use std::sync::Mutex;

use argon2::password_hash::{
    rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString,
};
use argon2::Argon2;
use rusqlite::{params, Connection};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::connectors;
use crate::parsers::ItemDraft;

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

impl Db {
    pub fn open(path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS users(id INTEGER PRIMARY KEY, username TEXT UNIQUE NOT NULL, pass_hash TEXT NOT NULL, created_at INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS sessions(token_hash TEXT PRIMARY KEY, user_id INTEGER NOT NULL REFERENCES users(id), expires_at INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS user_connectors(user_id INTEGER NOT NULL, connector_id TEXT NOT NULL, enabled INTEGER NOT NULL DEFAULT 0, config_json TEXT NOT NULL DEFAULT '{}', PRIMARY KEY(user_id, connector_id));
             CREATE TABLE IF NOT EXISTS items(id INTEGER PRIMARY KEY, source_id TEXT NOT NULL, external_id TEXT NOT NULL, title TEXT NOT NULL, url TEXT NOT NULL DEFAULT '', author TEXT, body TEXT, published_at TEXT, score INTEGER, fetched_at INTEGER NOT NULL, UNIQUE(source_id, external_id));
             CREATE TABLE IF NOT EXISTS fetch_runs(id INTEGER PRIMARY KEY, user_id INTEGER NOT NULL, started_at INTEGER NOT NULL, summary TEXT NOT NULL);"
        )?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn create_user(&self, username: &str, password: &str) -> Result<i64, String> {
        if username.trim().is_empty() || password.len() < 6 {
            return Err("username required, password >= 6 chars".into());
        }
        let salt = SaltString::generate(&mut OsRng);
        let hash = Argon2::default()
            .hash_password(password.as_bytes(), &salt)
            .map_err(|e| e.to_string())?
            .to_string();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO users(username, pass_hash, created_at) VALUES(?1,?2,?3)",
            params![username, hash, now()],
        )
        .map_err(|e| {
            if e.to_string().contains("UNIQUE") {
                "username taken".to_string()
            } else {
                e.to_string()
            }
        })?;
        let id = conn.last_insert_rowid();
        for def in connectors::all() {
            conn.execute(
                "INSERT INTO user_connectors(user_id, connector_id, enabled, config_json) VALUES(?1,?2,?3,?4)",
                params![id, def.id, def.default_enabled as i64, def.default_config.to_string()],
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(id)
    }

    pub fn verify_user(&self, username: &str, password: &str) -> Option<i64> {
        let conn = self.conn.lock().unwrap();
        let (id, hash): (i64, String) = conn
            .query_row(
                "SELECT id, pass_hash FROM users WHERE username=?1",
                params![username],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok()?;
        let parsed = PasswordHash::new(&hash).ok()?;
        Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .ok()?;
        Some(id)
    }

    pub fn username(&self, user_id: i64) -> Option<String> {
        self.conn
            .lock()
            .unwrap()
            .query_row(
                "SELECT username FROM users WHERE id=?1",
                params![user_id],
                |r| r.get(0),
            )
            .ok()
    }

    pub fn create_session(&self, user_id: i64) -> String {
        use rand::RngCore;
        let mut buf = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut buf);
        let token = hex::encode(buf);
        self.conn
            .lock()
            .unwrap()
            .execute(
                "INSERT INTO sessions(token_hash, user_id, expires_at) VALUES(?1,?2,?3)",
                params![hash_token(&token), user_id, now() + 7 * 86400],
            )
            .ok();
        token
    }

    pub fn user_from_token(&self, token: &str) -> Option<i64> {
        let h = hash_token(token);
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM sessions WHERE expires_at<?1", params![now()])
            .ok();
        conn.query_row(
            "SELECT user_id FROM sessions WHERE token_hash=?1",
            params![h],
            |r| r.get(0),
        )
        .ok()
    }

    pub fn delete_session(&self, token: &str) {
        self.conn
            .lock()
            .unwrap()
            .execute(
                "DELETE FROM sessions WHERE token_hash=?1",
                params![hash_token(token)],
            )
            .ok();
    }

    /// Ensure rows exist for every registry connector (covers pre-registry rows).
    pub fn user_connectors(&self, user_id: i64) -> Vec<UserConnector> {
        let conn = self.conn.lock().unwrap();
        for def in connectors::all() {
            conn.execute(
                "INSERT OR IGNORE INTO user_connectors(user_id, connector_id, enabled, config_json) VALUES(?1,?2,?3,?4)",
                params![
                    user_id,
                    def.id,
                    def.default_enabled as i64,
                    def.default_config.to_string()
                ],
            )
            .ok();
        }
        let mut stmt = conn
            .prepare(
                "SELECT connector_id, enabled, config_json FROM user_connectors WHERE user_id=?1 ORDER BY connector_id",
            )
            .unwrap();
        let rows = stmt
            .query_map(params![user_id], |r| {
                let cfg: String = r.get(2)?;
                Ok(UserConnector {
                    connector_id: r.get(0)?,
                    enabled: r.get::<_, i64>(1)? != 0,
                    config: serde_json::from_str(&cfg).unwrap_or(Value::Object(Default::default())),
                })
            })
            .unwrap();
        rows.filter_map(|r| r.ok()).collect()
    }

    pub fn set_enabled(&self, user_id: i64, connector_id: &str, enabled: bool) {
        self.conn
            .lock()
            .unwrap()
            .execute(
                "UPDATE user_connectors SET enabled=?1 WHERE user_id=?2 AND connector_id=?3",
                params![enabled as i64, user_id, connector_id],
            )
            .ok();
    }

    pub fn set_config(&self, user_id: i64, connector_id: &str, config: Value) {
        self.conn
            .lock()
            .unwrap()
            .execute(
                "UPDATE user_connectors SET config_json=?1 WHERE user_id=?2 AND connector_id=?3",
                params![config.to_string(), user_id, connector_id],
            )
            .ok();
    }

    pub fn upsert_items(&self, source_id: &str, items: &[ItemDraft]) -> usize {
        let conn = self.conn.lock().unwrap();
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
            conn.execute("INSERT INTO items(source_id, external_id, title, url, author, body, published_at, score, fetched_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)
                ON CONFLICT(source_id, external_id) DO UPDATE SET title=excluded.title, url=excluded.url, author=excluded.author, body=excluded.body, published_at=excluded.published_at, score=excluded.score, fetched_at=excluded.fetched_at",
                params![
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
            )
            .ok();
            n += 1;
        }
        n
    }

    pub fn feed_for_user(&self, user_id: i64, limit: usize) -> Vec<ItemRow> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT i.source_id, i.external_id, i.title, i.url, i.author, i.body, i.published_at FROM items i
             JOIN user_connectors uc ON uc.connector_id = i.source_id AND uc.user_id=?1 AND uc.enabled=1
             ORDER BY i.fetched_at DESC, i.id DESC LIMIT ?2",
            )
            .unwrap();
        let rows = stmt
            .query_map(params![user_id, limit as i64], |r| {
                Ok(ItemRow {
                    source_id: r.get(0)?,
                    external_id: r.get(1)?,
                    title: r.get(2)?,
                    url: r.get(3)?,
                    author: r.get(4)?,
                    body: r.get(5)?,
                    published_at: r.get(6)?,
                })
            })
            .unwrap();
        rows.filter_map(|r| r.ok()).collect()
    }

    pub fn record_fetch(&self, user_id: i64, summary: &str) {
        self.conn
            .lock()
            .unwrap()
            .execute(
                "INSERT INTO fetch_runs(user_id, started_at, summary) VALUES(?1,?2,?3)",
                params![user_id, now(), summary],
            )
            .ok();
    }

    pub fn counts(&self) -> (i64, i64) {
        let conn = self.conn.lock().unwrap();
        let items: i64 = conn
            .query_row("SELECT COUNT(*) FROM items", [], |r| r.get(0))
            .unwrap_or(0);
        let users: i64 = conn
            .query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))
            .unwrap_or(0);
        (items, users)
    }
}
