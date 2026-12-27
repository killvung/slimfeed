use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};

use rusqlite::{params, Connection, ErrorCode, OptionalExtension, Transaction};
use rusqlite_migration::{HookResult, Migrations, M};
use serde_json::Value;

use crate::parsers::{parse_published_at, ItemDraft};

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("username taken")]
    UsernameTaken,
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("migration failed: {0}")]
    Migration(#[from] rusqlite_migration::Error),
}

pub type DbResult<T> = Result<T, DbError>;

const INIT_SQL: &str = include_str!("../migrations/01_init.sql");

/// Applied in order; progress is tracked in SQLite's `user_version`. Append only.
///
/// To change the schema, add `migrations/NN_name.sql` and append
/// `M::up(include_str!("../migrations/NN_name.sql"))`. Never edit or reorder an existing entry:
/// databases already past it will not run it again.
fn migrations() -> Migrations<'static> {
    Migrations::new(vec![
        M::up_with_hook(INIT_SQL, drop_legacy_items),
        M::up(include_str!("../migrations/02_item_description.sql")),
        M::up_with_hook(
            include_str!("../migrations/03_item_published_at_ts.sql"),
            create_items_index,
        ),
        M::up(include_str!("../migrations/04_connector_instances.sql")),
        M::up(include_str!("../migrations/05_fetch_health.sql")),
        M::up(include_str!("../migrations/06_reading_state.sql")),
        M::up(include_str!("../migrations/07_rules.sql")),
        M::up(include_str!("../migrations/08_thumbnails.sql")),
        M::up(include_str!("../migrations/09_api_token.sql")),
    ])
}

/// `items` is a cache, so tables from before `user_id` existed are dropped rather than migrated.
fn drop_legacy_items(tx: &Transaction) -> HookResult {
    let has_user_id: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('items') WHERE name='user_id')",
        [],
        |r| r.get(0),
    )?;
    if !has_user_id {
        tx.execute_batch("DROP TABLE items")?;
        tx.execute_batch(INIT_SQL)?;
    }
    Ok(())
}

/// Feed ordering index. Skipped when `items` predates `user_id`; such a
/// database is already unusable and must still open so it can be inspected.
fn create_items_index(tx: &Transaction) -> HookResult {
    let has_user_id: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('items') WHERE name='user_id')",
        [],
        |r| r.get(0),
    )?;
    if has_user_id {
        tx.execute_batch(
            "CREATE INDEX IF NOT EXISTS items_user_fetched \
             ON items(user_id, fetched_at DESC, id DESC)",
        )?;
    }
    Ok(())
}

pub struct Db {
    conn: Mutex<Connection>,
    /// Read-only connections. WAL lets them run beside the writer; the
    /// 2026-12-24 benchmark showed every read queueing on one mutex.
    reads: Vec<Mutex<Connection>>,
    next_read: AtomicUsize,
}

pub struct Rule {
    pub id: i64,
    pub pattern: String,
    pub action: String,
}

pub struct UserConnector {
    pub connector_id: String,
    pub enabled: bool,
    pub config: Value,
    /// Registry connector this row is a user-defined instance of; `None` for
    /// the built-in row whose `connector_id` is the registry id.
    pub instance_of: Option<String>,
    /// Display name override, set for instances.
    pub name: Option<String>,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub last_fetch_at: Option<i64>,
    pub last_success_at: Option<i64>,
    pub last_error: Option<String>,
    pub consecutive_failures: i64,
}
pub struct ItemRow {
    pub source_id: String,
    pub external_id: String,
    pub title: String,
    pub url: String,
    pub author: Option<String>,
    pub body: Option<String>,
    pub description: Option<String>,
    /// Epoch seconds, parsed from the source date at ingest.
    pub published_at: Option<i64>,
    pub fetched_at: i64,
    pub score: Option<i64>,
    pub read_at: Option<i64>,
    pub saved: bool,
    pub hidden: bool,
    pub discussion_url: Option<String>,
    pub thumbnail_url: Option<String>,
    /// Other sources carrying the same canonical URL (dedupe).
    pub also_in: Vec<String>,
}

/// Feed selection. Defaults: newest first, hidden excluded.
#[derive(Default)]
pub struct FeedFilter {
    pub limit: usize,
    pub offset: usize,
    pub query: Option<String>,
    pub source: Option<String>,
    pub unread_only: bool,
    pub saved_only: bool,
    pub include_hidden: bool,
    pub sort: FeedSort,
    /// Rank `query` by embedding similarity instead of substring match.
    pub semantic: bool,
    /// Only items fetched after this epoch second (digest window in SQL).
    pub fetched_since: Option<i64>,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum FeedSort {
    #[default]
    New,
    Score,
    /// Rank by similarity to saved/read items.
    Taste,
}

fn item_text(i: &ItemRow) -> String {
    format!(
        "{} {} {}",
        i.title,
        i.description.as_deref().unwrap_or(""),
        i.body.as_deref().unwrap_or("")
    )
}

/// Canonical form for cross-source dedupe: lowercase scheme/host, no
/// tracking parameters, no fragment, no trailing slash.
pub fn canonical_url(url: &str) -> Option<String> {
    let parsed = reqwest::Url::parse(url.trim()).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    let mut out = format!(
        "{}://{}",
        parsed.scheme(),
        parsed.host_str()?.to_lowercase()
    );
    if let Some(port) = parsed.port() {
        out.push_str(&format!(":{port}"));
    }
    let path = parsed.path().trim_end_matches('/');
    out.push_str(if path.is_empty() { "/" } else { path });
    let kept: Vec<String> = parsed
        .query_pairs()
        .filter(|(k, _)| {
            !k.starts_with("utm_") && !matches!(k.as_ref(), "fbclid" | "gclid" | "ref" | "source")
        })
        .map(|(k, v)| format!("{k}={v}"))
        .collect();
    if !kept.is_empty() {
        out.push('?');
        out.push_str(&kept.join("&"));
    }
    Some(out)
}

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

fn is_unique_violation(e: &rusqlite::Error) -> bool {
    matches!(e, rusqlite::Error::SqliteFailure(f, _) if f.code == ErrorCode::ConstraintViolation)
}

/// Fills `published_at_ts` for rows stored before migration 03. Runs on every
/// open; after the first pass the select matches nothing.
fn backfill_published_at_ts(conn: &mut Connection) -> DbResult<()> {
    let rows: Vec<(i64, String)> = {
        let mut stmt = conn.prepare(
            "SELECT id, published_at FROM items \
             WHERE published_at_ts IS NULL AND published_at IS NOT NULL",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect::<Result<_, _>>()?
    };
    if rows.is_empty() {
        return Ok(());
    }
    let tx = conn.transaction()?;
    for (id, published_at) in rows {
        if let Some(ts) = parse_published_at(&published_at) {
            tx.execute(
                "UPDATE items SET published_at_ts=?1 WHERE id=?2",
                params![ts, id],
            )?;
        }
    }
    tx.commit()?;
    Ok(())
}

impl Db {
    pub fn open(path: &str) -> DbResult<Self> {
        let mut conn = Connection::open(path)?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA busy_timeout=5000;")?;
        migrations().to_latest(&mut conn)?;
        backfill_published_at_ts(&mut conn)?;
        let reads = if path == ":memory:" {
            Vec::new()
        } else {
            (0..4)
                .map(|_| {
                    let c = Connection::open(path)?;
                    c.execute_batch("PRAGMA busy_timeout=5000; PRAGMA query_only=ON;")?;
                    Ok(Mutex::new(c))
                })
                .collect::<DbResult<Vec<_>>>()?
        };
        Ok(Self {
            conn: Mutex::new(conn),
            reads,
            next_read: AtomicUsize::new(0),
        })
    }

    fn conn(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A pooled read connection, or the writer when there is no pool
    /// (in-memory databases in tests).
    fn read_conn(&self) -> MutexGuard<'_, Connection> {
        if self.reads.is_empty() {
            return self.conn();
        }
        let idx = self.next_read.fetch_add(1, Ordering::Relaxed) % self.reads.len();
        self.reads[idx].lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn read_pool_size(&self) -> usize {
        self.reads.len()
    }

    pub fn insert_user(&self, username: &str, pass_hash: &str) -> DbResult<i64> {
        let conn = self.conn();
        conn.execute(
            "INSERT INTO users(username, pass_hash, created_at) VALUES(?1,?2,?3)",
            params![username, pass_hash, now()],
        )
        .map_err(|e| {
            if is_unique_violation(&e) {
                DbError::UsernameTaken
            } else {
                e.into()
            }
        })?;
        Ok(conn.last_insert_rowid())
    }

    /// Returns `(user_id, pass_hash)`.
    pub fn user_credentials(&self, username: &str) -> DbResult<Option<(i64, String)>> {
        Ok(self
            .read_conn()
            .query_row(
                "SELECT id, pass_hash FROM users WHERE username=?1",
                params![username],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?)
    }

    pub fn username(&self, user_id: i64) -> DbResult<Option<String>> {
        Ok(self
            .read_conn()
            .query_row(
                "SELECT username FROM users WHERE id=?1",
                params![user_id],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Also purges expired sessions.
    pub fn insert_session(&self, token_hash: &str, user_id: i64, expires_at: i64) -> DbResult<()> {
        let conn = self.conn();
        conn.execute("DELETE FROM sessions WHERE expires_at<?1", params![now()])?;
        conn.execute(
            "INSERT INTO sessions(token_hash, user_id, expires_at) VALUES(?1,?2,?3)",
            params![token_hash, user_id, expires_at],
        )?;
        Ok(())
    }

    pub fn user_from_token_hash(&self, token_hash: &str) -> DbResult<Option<i64>> {
        Ok(self
            .read_conn()
            .query_row(
                "SELECT user_id FROM sessions WHERE token_hash=?1 AND expires_at>=?2",
                params![token_hash, now()],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn delete_session_hash(&self, token_hash: &str) -> DbResult<()> {
        self.conn().execute(
            "DELETE FROM sessions WHERE token_hash=?1",
            params![token_hash],
        )?;
        Ok(())
    }

    /// Inserts `(connector_id, enabled, config_json)` rows; existing rows are left untouched.
    pub fn seed_connectors(&self, user_id: i64, defaults: &[(&str, bool, String)]) -> DbResult<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        for (connector_id, enabled, config_json) in defaults {
            tx.execute(
                "INSERT OR IGNORE INTO user_connectors(user_id, connector_id, enabled, config_json) VALUES(?1,?2,?3,?4)",
                params![user_id, connector_id, *enabled as i64, config_json],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn user_connectors(&self, user_id: i64) -> DbResult<Vec<UserConnector>> {
        let conn = self.read_conn();
        let mut stmt = conn.prepare(
            "SELECT connector_id, enabled, config_json, instance_of, name, etag, last_modified, last_fetch_at, last_success_at, last_error, consecutive_failures FROM user_connectors WHERE user_id=?1 ORDER BY rowid",
        )?;
        let rows = stmt.query_map(params![user_id], |r| {
            let cfg: String = r.get(2)?;
            Ok(UserConnector {
                connector_id: r.get(0)?,
                enabled: r.get::<_, i64>(1)? != 0,
                config: serde_json::from_str(&cfg).unwrap_or(Value::Object(Default::default())),
                instance_of: r.get(3)?,
                name: r.get(4)?,
                etag: r.get(5)?,
                last_modified: r.get(6)?,
                last_fetch_at: r.get(7)?,
                last_success_at: r.get(8)?,
                last_error: r.get(9)?,
                consecutive_failures: r.get(10)?,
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

    pub fn create_instance(
        &self,
        user_id: i64,
        connector_id: &str,
        instance_of: &str,
        name: &str,
        config: &Value,
    ) -> DbResult<()> {
        self.conn().execute(
            "INSERT INTO user_connectors(user_id, connector_id, enabled, config_json, instance_of, name) VALUES(?1,?2,1,?3,?4,?5)",
            params![user_id, connector_id, config.to_string(), instance_of, name],
        )?;
        Ok(())
    }

    /// Creates many instances in one transaction (OPML import).
    pub fn create_instances(
        &self,
        user_id: i64,
        instances: &[(String, String, String, Value)],
    ) -> DbResult<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        for (connector_id, instance_of, name, config) in instances {
            tx.execute(
                "INSERT INTO user_connectors(user_id, connector_id, enabled, config_json, instance_of, name) VALUES(?1,?2,1,?3,?4,?5)",
                params![user_id, connector_id, config.to_string(), instance_of, name],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn set_name(&self, user_id: i64, connector_id: &str, name: &str) -> DbResult<()> {
        self.conn().execute(
            "UPDATE user_connectors SET name=?1 WHERE user_id=?2 AND connector_id=?3",
            params![name, user_id, connector_id],
        )?;
        Ok(())
    }

    /// Deletes a user-defined instance and its items. Returns false when the
    /// row does not exist or is a built-in connector.
    pub fn delete_instance(&self, user_id: i64, connector_id: &str) -> DbResult<bool> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let deleted = tx.execute(
            "DELETE FROM user_connectors WHERE user_id=?1 AND connector_id=?2 AND instance_of IS NOT NULL",
            params![user_id, connector_id],
        )?;
        if deleted > 0 {
            tx.execute(
                "DELETE FROM items WHERE user_id=?1 AND source_id=?2",
                params![user_id, connector_id],
            )?;
        }
        tx.commit()?;
        Ok(deleted > 0)
    }

    /// Items fetched under the previous config are dropped when it changes.
    pub fn set_config(&self, user_id: i64, connector_id: &str, config: Value) -> DbResult<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let changed = tx.execute(
            "UPDATE user_connectors SET config_json=?1, etag=NULL, last_modified=NULL WHERE user_id=?2 AND connector_id=?3 AND config_json<>?1",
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
            let fetched_at = now();
            // A source date far in the future is a broken clock, not news;
            // clamp it so the item cannot pin itself to the top of the feed.
            let published_at_ts = it
                .published_at
                .as_deref()
                .and_then(parse_published_at)
                .map(|ts| ts.min(fetched_at + 3600));
            tx.execute(
                "INSERT INTO items(user_id, source_id, external_id, title, url, author, body, \
                 description, published_at, published_at_ts, score, fetched_at, discussion_url, canonical_url, thumbnail_url) \
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15) \
                 ON CONFLICT(user_id, source_id, external_id) DO UPDATE SET \
                 title=excluded.title, url=excluded.url, author=excluded.author, \
                 body=excluded.body, description=excluded.description, \
                 published_at=excluded.published_at, \
                 published_at_ts=excluded.published_at_ts, score=excluded.score, \
                 fetched_at=excluded.fetched_at, discussion_url=excluded.discussion_url, \
                 canonical_url=excluded.canonical_url, thumbnail_url=excluded.thumbnail_url",
                params![
                    user_id,
                    source_id,
                    ext,
                    it.title.chars().take(500).collect::<String>(),
                    it.url,
                    it.author,
                    it.body
                        .as_ref()
                        .map(|b| b.chars().take(2000).collect::<String>()),
                    it.description
                        .as_ref()
                        .map(|d| d.chars().take(500).collect::<String>()),
                    it.published_at,
                    published_at_ts,
                    it.score,
                    fetched_at,
                    it.discussion_url,
                    canonical_url(&it.url),
                    it.thumbnail_url
                ],
            )?;
            n += 1;
        }
        tx.commit()?;
        Ok(n)
    }

    pub fn feed_for_user(&self, user_id: i64, limit: usize) -> DbResult<Vec<ItemRow>> {
        self.feed_filtered(
            user_id,
            &FeedFilter {
                limit,
                ..Default::default()
            },
        )
    }

    pub fn feed_filtered(&self, user_id: i64, f: &FeedFilter) -> DbResult<Vec<ItemRow>> {
        let mut sql = String::from(
            "SELECT i.source_id, i.external_id, i.title, i.url, i.author, i.body, \
             i.description, i.published_at_ts, i.fetched_at, i.score, i.read_at, \
             i.saved_at, i.hidden_at, i.discussion_url, i.canonical_url, i.thumbnail_url \
             FROM items i \
             JOIN user_connectors uc \
               ON uc.user_id = i.user_id AND uc.connector_id = i.source_id AND uc.enabled=1 \
             WHERE i.user_id=?",
        );
        let mut params: Vec<Box<dyn rusqlite::ToSql>> = vec![Box::new(user_id)];
        if !f.include_hidden {
            sql.push_str(" AND i.hidden_at IS NULL");
        }
        if let Some(since) = f.fetched_since {
            sql.push_str(" AND i.fetched_at > ?");
            params.push(Box::new(since));
        }
        if f.unread_only {
            sql.push_str(" AND i.read_at IS NULL");
        }
        if f.saved_only {
            sql.push_str(" AND i.saved_at IS NOT NULL");
        }
        if let Some(source) = &f.source {
            sql.push_str(" AND i.source_id=?");
            params.push(Box::new(source.clone()));
        }
        if let Some(q) = &f.query {
            if !f.semantic {
                let like = format!("%{}%", q.replace('%', "\\%").replace('_', "\\_"));
                sql.push_str(
                    " AND (i.title LIKE ? ESCAPE '\\' OR i.body LIKE ? ESCAPE '\\' \
                 OR i.description LIKE ? ESCAPE '\\' OR i.author LIKE ? ESCAPE '\\')",
                );
                for _ in 0..4 {
                    params.push(Box::new(like.clone()));
                }
            }
        }
        sql.push_str(
            " AND (i.saved_at IS NOT NULL OR NOT EXISTS (SELECT 1 FROM user_rules r \
             WHERE r.user_id=i.user_id AND r.action='hide' \
             AND (i.title LIKE '%' || r.pattern || '%' \
             OR i.author LIKE '%' || r.pattern || '%')))",
        );
        if f.sort == FeedSort::Score {
            sql.push_str(" ORDER BY i.score DESC NULLS LAST, COALESCE(i.published_at_ts, i.fetched_at) DESC, i.id DESC");
        } else {
            sql.push_str(" ORDER BY COALESCE(i.published_at_ts, i.fetched_at) DESC, i.id DESC");
        }
        sql.push_str(" LIMIT ? OFFSET ?");
        // Fetch extra rows so dedupe can collapse cross-source duplicates
        // without shrinking the page.
        params.push(Box::new(
            (f.limit + f.offset).saturating_mul(3).max(1) as i64
        ));
        params.push(Box::new(0i64));

        // Block scope drops the connection lock before taste ranking queries
        // signal texts through the same mutex.
        let mut out: Vec<ItemRow> = {
            let conn = self.read_conn();
            let mut stmt = conn.prepare(&sql)?;
            let param_refs: Vec<&dyn rusqlite::ToSql> = params.iter().map(|p| p.as_ref()).collect();
            let rows = stmt.query_map(param_refs.as_slice(), |r| {
                Ok((
                    ItemRow {
                        source_id: r.get(0)?,
                        external_id: r.get(1)?,
                        title: r.get(2)?,
                        url: r.get(3)?,
                        author: r.get(4)?,
                        body: r.get(5)?,
                        description: r.get(6)?,
                        published_at: r.get(7)?,
                        fetched_at: r.get(8)?,
                        score: r.get(9)?,
                        read_at: r.get(10)?,
                        saved: r.get::<_, Option<i64>>(11)?.is_some(),
                        hidden: r.get::<_, Option<i64>>(12)?.is_some(),
                        discussion_url: r.get(13)?,
                        thumbnail_url: r.get(15)?,
                        also_in: Vec::new(),
                    },
                    r.get::<_, Option<String>>(14)?,
                ))
            })?;
            let mut seen: std::collections::HashMap<String, usize> = Default::default();
            let mut out: Vec<ItemRow> = Vec::new();
            for row in rows {
                let (item, canonical) = row?;
                if let Some(key) = canonical.filter(|c| !c.is_empty()) {
                    if let Some(&idx) = seen.get(&key) {
                        if !out[idx].also_in.contains(&item.source_id) {
                            out[idx].also_in.push(item.source_id);
                        }
                        continue;
                    }
                    seen.insert(key, out.len());
                }
                out.push(item);
            }
            out
        };
        // Embedding ranking (taste / semantic) over the deduped page pool.
        let rank_vector = if f.semantic {
            f.query.as_deref().map(crate::embed::embed)
        } else if f.sort == FeedSort::Taste {
            let signals: Vec<_> = self
                .signal_texts(user_id)?
                .iter()
                .map(|t| crate::embed::embed(t))
                .collect();
            crate::embed::centroid(&signals)
        } else {
            None
        };
        if let Some(vector) = rank_vector {
            let mut scored: Vec<(f32, ItemRow)> = out
                .into_iter()
                .map(|item| {
                    let score =
                        crate::embed::cosine(&vector, &crate::embed::embed(&item_text(&item)));
                    (score, item)
                })
                .filter(|(score, _)| !f.semantic || *score > 0.05)
                .collect();
            scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
            out = scored.into_iter().map(|(_, item)| item).collect();
        }
        Ok(out.into_iter().skip(f.offset).take(f.limit).collect())
    }

    /// Sets read/saved/hidden. Returns the updated row, or `None` when the
    /// item does not belong to the user.
    pub fn set_item_state(
        &self,
        user_id: i64,
        source_id: &str,
        external_id: &str,
        read: Option<bool>,
        saved: Option<bool>,
        hidden: Option<bool>,
    ) -> DbResult<Option<ItemRow>> {
        {
            let conn = self.conn();
            let stamp = |on: Option<bool>| on.map(|b| b.then(now));
            let changed = conn.execute(
                "UPDATE items SET \
                 read_at = CASE WHEN ?1 IS NULL THEN read_at ELSE ?2 END, \
                 saved_at = CASE WHEN ?3 IS NULL THEN saved_at ELSE ?4 END, \
                 hidden_at = CASE WHEN ?5 IS NULL THEN hidden_at ELSE ?6 END \
                 WHERE user_id=?7 AND source_id=?8 AND external_id=?9",
                params![
                    read.map(|b| b as i64),
                    stamp(read).flatten(),
                    saved.map(|b| b as i64),
                    stamp(saved).flatten(),
                    hidden.map(|b| b as i64),
                    stamp(hidden).flatten(),
                    user_id,
                    source_id,
                    external_id
                ],
            )?;
            if changed == 0 {
                return Ok(None);
            }
        }
        let items = self.feed_filtered(
            user_id,
            &FeedFilter {
                limit: 500,
                include_hidden: true,
                source: Some(source_id.to_string()),
                ..Default::default()
            },
        )?;
        Ok(items.into_iter().find(|i| i.external_id == external_id))
    }

    /// Records one connector's fetch outcome for health display and the
    /// next conditional request. `validators` replaces the stored
    /// ETag/Last-Modified when the upstream sent new ones.
    pub fn record_connector_fetch(
        &self,
        user_id: i64,
        connector_id: &str,
        error: Option<&str>,
        validators: Option<(&Option<String>, &Option<String>)>,
    ) -> DbResult<()> {
        let conn = self.conn();
        match (error, validators) {
            (None, Some((etag, last_modified))) => conn.execute(
                "UPDATE user_connectors SET last_fetch_at=?1, last_success_at=?1, last_error=NULL, consecutive_failures=0, etag=?2, last_modified=?3 WHERE user_id=?4 AND connector_id=?5",
                params![now(), etag, last_modified, user_id, connector_id],
            )?,
            (None, None) => conn.execute(
                "UPDATE user_connectors SET last_fetch_at=?1, last_success_at=?1, last_error=NULL, consecutive_failures=0 WHERE user_id=?2 AND connector_id=?3",
                params![now(), user_id, connector_id],
            )?,
            (Some(error), _) => conn.execute(
                "UPDATE user_connectors SET last_fetch_at=?1, last_error=?2, consecutive_failures=consecutive_failures+1 WHERE user_id=?3 AND connector_id=?4",
                params![now(), error, user_id, connector_id],
            )?,
        };
        Ok(())
    }

    pub fn all_user_ids(&self) -> DbResult<Vec<i64>> {
        let conn = self.read_conn();
        let mut stmt = conn.prepare("SELECT id FROM users ORDER BY id")?;
        let rows = stmt.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn create_rule(&self, user_id: i64, pattern: &str, action: &str) -> DbResult<Rule> {
        let conn = self.conn();
        conn.execute(
            "INSERT INTO user_rules(user_id, pattern, action, created_at) VALUES(?1,?2,?3,?4)",
            params![user_id, pattern, action, now()],
        )?;
        Ok(Rule {
            id: conn.last_insert_rowid(),
            pattern: pattern.to_string(),
            action: action.to_string(),
        })
    }

    pub fn rules_for_user(&self, user_id: i64) -> DbResult<Vec<Rule>> {
        let conn = self.read_conn();
        let mut stmt = conn
            .prepare("SELECT id, pattern, action FROM user_rules WHERE user_id=?1 ORDER BY id")?;
        let rows = stmt.query_map(params![user_id], |r| {
            Ok(Rule {
                id: r.get(0)?,
                pattern: r.get(1)?,
                action: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn delete_rule(&self, user_id: i64, id: i64) -> DbResult<bool> {
        Ok(self.conn().execute(
            "DELETE FROM user_rules WHERE user_id=?1 AND id=?2",
            params![user_id, id],
        )? > 0)
    }

    /// Retention: drop unsaved items fetched before `cutoff` (epoch seconds).
    pub fn prune_items(&self, cutoff: i64) -> DbResult<usize> {
        Ok(self.conn().execute(
            "DELETE FROM items WHERE fetched_at < ?1 AND saved_at IS NULL",
            params![cutoff],
        )?)
    }

    /// Top items fetched since `since` (epoch seconds), best score first.
    pub fn digest_items(&self, user_id: i64, since: i64, limit: usize) -> DbResult<Vec<ItemRow>> {
        self.feed_filtered(
            user_id,
            &FeedFilter {
                limit,
                sort: FeedSort::Score,
                fetched_since: Some(since),
                ..Default::default()
            },
        )
    }

    pub fn set_api_token_hash(&self, user_id: i64, hash: &str) -> DbResult<()> {
        self.conn().execute(
            "UPDATE users SET api_token_hash=?1 WHERE id=?2",
            params![hash, user_id],
        )?;
        Ok(())
    }

    pub fn user_from_api_token_hash(&self, hash: &str) -> DbResult<Option<i64>> {
        Ok(self
            .read_conn()
            .query_row(
                "SELECT id FROM users WHERE api_token_hash=?1",
                params![hash],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn user_id_by_name(&self, username: &str) -> DbResult<Option<i64>> {
        Ok(self
            .read_conn()
            .query_row(
                "SELECT id FROM users WHERE username=?1",
                params![username],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Title+description of saved/read items: the taste signal.
    pub fn signal_texts(&self, user_id: i64) -> DbResult<Vec<String>> {
        let conn = self.read_conn();
        let mut stmt = conn.prepare(
            "SELECT title, description, body FROM items WHERE user_id=?1 \
             AND (saved_at IS NOT NULL OR read_at IS NOT NULL) \
             ORDER BY COALESCE(saved_at, read_at) DESC LIMIT 100",
        )?;
        let rows = stmt.query_map(params![user_id], |r| {
            Ok(format!(
                "{} {} {}",
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                r.get::<_, Option<String>>(2)?.unwrap_or_default()
            ))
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

    pub fn user_count(&self) -> DbResult<i64> {
        Ok(self
            .read_conn()
            .query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))?)
    }

    pub fn counts(&self) -> DbResult<(i64, i64)> {
        let conn = self.read_conn();
        let items: i64 = conn.query_row("SELECT COUNT(*) FROM items", [], |r| r.get(0))?;
        let users: i64 = conn.query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))?;
        Ok((items, users))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    static N: AtomicU32 = AtomicU32::new(0);

    const LEGACY_ITEMS: &str = "
        CREATE TABLE items(id INTEGER PRIMARY KEY, source_id TEXT NOT NULL, external_id TEXT NOT NULL, title TEXT NOT NULL, url TEXT NOT NULL DEFAULT '', author TEXT, body TEXT, published_at TEXT, score INTEGER, fetched_at INTEGER NOT NULL, UNIQUE(source_id, external_id));
        INSERT INTO items(source_id, external_id, title, fetched_at) VALUES('hn', '1', 'old', 0);
    ";

    fn temp_db() -> String {
        let n = N.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!("fa-db-{}-{n}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        path.to_string_lossy().into_owned()
    }

    fn user_version(conn: &Connection) -> i64 {
        conn.query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap()
    }

    fn has_user_id(conn: &Connection) -> bool {
        conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('items') WHERE name='user_id')",
            [],
            |r| r.get(0),
        )
        .unwrap()
    }

    fn item_count(conn: &Connection) -> i64 {
        conn.query_row("SELECT COUNT(*) FROM items", [], |r| r.get(0))
            .unwrap()
    }

    #[test]
    fn migrations_validate() {
        migrations().validate().unwrap();
    }

    #[test]
    fn open_returns_migration_error_when_db_is_ahead() {
        let path = temp_db();
        Connection::open(&path)
            .unwrap()
            .execute_batch("PRAGMA user_version = 99")
            .unwrap();

        assert!(matches!(Db::open(&path), Err(DbError::Migration(_))));
    }

    #[test]
    fn upgrades_legacy_items() {
        let path = temp_db();
        Connection::open(&path)
            .unwrap()
            .execute_batch(LEGACY_ITEMS)
            .unwrap();

        let db = Db::open(&path).unwrap();
        let conn = db.conn();
        assert_eq!(user_version(&conn), 9);
        assert!(has_user_id(&conn));
        assert_eq!(item_count(&conn), 0);
    }

    #[test]
    fn legacy_cleanup_only_runs_before_v1() {
        let path = temp_db();
        Connection::open(&path)
            .unwrap()
            .execute_batch(&format!("{LEGACY_ITEMS} PRAGMA user_version = 1;"))
            .unwrap();

        let db = Db::open(&path).unwrap();
        let conn = db.conn();
        assert!(!has_user_id(&conn));
        assert_eq!(item_count(&conn), 1);
    }

    #[test]
    fn reopen_is_noop() {
        let path = temp_db();
        let id = Db::open(&path)
            .unwrap()
            .insert_user("alice", "hash")
            .unwrap();

        let db = Db::open(&path).unwrap();
        assert_eq!(
            db.user_credentials("alice").unwrap().map(|(id, _)| id),
            Some(id)
        );
        assert_eq!(user_version(&db.conn()), 9);
    }

    fn db_with_enabled(connector_id: &str) -> (Db, i64) {
        let db = Db::open(&temp_db()).unwrap();
        let uid = db.insert_user("u", "hash").unwrap();
        db.seed_connectors(uid, &[(connector_id, true, "{}".into())])
            .unwrap();
        (db, uid)
    }

    fn draft_with_description(description: Option<String>) -> ItemDraft {
        ItemDraft {
            external_id: "1".into(),
            title: "T".into(),
            url: "https://x/1".into(),
            author: None,
            body: None,
            description,
            published_at: None,
            score: None,
            discussion_url: None,
            thumbnail_url: None,
        }
    }

    #[test]
    fn description_round_trips() {
        let (db, uid) = db_with_enabled("hn");
        db.upsert_items(uid, "hn", &[draft_with_description(Some("short".into()))])
            .unwrap();
        db.upsert_items(uid, "hn", &[draft_with_description(Some("updated".into()))])
            .unwrap();

        let rows = db.feed_for_user(uid, 10).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].description.as_deref(), Some("updated"));
    }

    #[test]
    fn file_db_has_a_read_pool() {
        let path = std::env::temp_dir().join(format!("slimfeed-pool-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let db = Db::open(&path.to_string_lossy()).unwrap();
        assert_eq!(db.read_pool_size(), 4);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn prune_removes_old_unsaved_items_only() {
        let (db, uid) = db_with_enabled("hn");
        db.upsert_items(uid, "hn", &[draft_with_description(None)])
            .unwrap();
        // Everything is older than a future cutoff; unsaved goes.
        assert_eq!(db.prune_items(i64::MAX).unwrap(), 1);
        db.upsert_items(uid, "hn", &[draft_with_description(None)])
            .unwrap();
        db.set_item_state(uid, "hn", "1", None, Some(true), None)
            .unwrap();
        assert_eq!(db.prune_items(i64::MAX).unwrap(), 0);
        assert_eq!(db.feed_for_user(uid, 10).unwrap().len(), 1);
    }

    #[test]
    fn description_is_capped_at_500_chars() {
        let (db, uid) = db_with_enabled("hn");
        db.upsert_items(uid, "hn", &[draft_with_description(Some("é".repeat(600)))])
            .unwrap();

        let rows = db.feed_for_user(uid, 10).unwrap();
        assert_eq!(rows[0].description.as_ref().unwrap().chars().count(), 500);
    }
}
