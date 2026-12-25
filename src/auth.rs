use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use argon2::password_hash::{
    rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString,
};
use argon2::Argon2;
use rand::RngCore;
use sha2::{Digest, Sha256};

use crate::connectors;
use crate::db::{Db, DbError, DbResult};

const SESSION_TTL_SECS: i64 = 7 * 86400;
pub const MAX_USERNAME_CHARS: usize = 64;
pub const MAX_PASSWORD_CHARS: usize = 256;
/// Jobs waiting for the hash thread. Beyond this, auth sheds load with 429
/// instead of queueing credential strings without bound.
const HASH_QUEUE_CAPACITY: usize = 16;
const AUTH_ATTEMPTS_PER_USERNAME: usize = 10;
const AUTH_ATTEMPTS_GLOBAL: usize = 300;
const AUTH_ATTEMPT_WINDOW: Duration = Duration::from_secs(5 * 60);

#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("{0}")]
    InvalidInput(String),
    #[error("too many authentication attempts; try again shortly")]
    RateLimited,
    #[error("registration is closed")]
    RegistrationClosed,
    #[error("authentication queue full; try again shortly")]
    QueueFull,
    #[error("username taken")]
    UsernameTaken,
    #[error("password hashing failed: {0}")]
    Hash(String),
    #[error(transparent)]
    Db(DbError),
}

impl From<DbError> for AuthError {
    fn from(e: DbError) -> Self {
        match e {
            DbError::UsernameTaken => AuthError::UsernameTaken,
            e => AuthError::Db(e),
        }
    }
}

pub fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

fn hash_password(password: &str) -> Result<String, AuthError> {
    let salt = SaltString::generate(&mut OsRng);
    Ok(Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| AuthError::Hash(e.to_string()))?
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

/// Blocking (Argon2): call from `spawn_blocking`.
/// Length caps checked before rate limiting and hashing, so oversized
/// credentials never reach the hash queue. `registering` adds the floor.
pub fn validate_credentials(
    username: &str,
    password: &str,
    registering: bool,
) -> Result<(), AuthError> {
    if username.trim().is_empty() || username.chars().count() > MAX_USERNAME_CHARS {
        return Err(AuthError::InvalidInput(format!(
            "username required, at most {MAX_USERNAME_CHARS} chars"
        )));
    }
    if password.chars().count() > MAX_PASSWORD_CHARS {
        return Err(AuthError::InvalidInput(format!(
            "password at most {MAX_PASSWORD_CHARS} chars"
        )));
    }
    if registering && password.chars().count() < 12 {
        return Err(AuthError::InvalidInput(
            "username required, password >= 12 chars".into(),
        ));
    }
    Ok(())
}

/// Registration policy from config: closed after the first user unless
/// `allow_registration`, and the `DEFAULT_USER` name is reserved for the
/// first account so it cannot be squatted once registration opens.
#[derive(Debug, Clone, Default)]
pub struct RegistrationPolicy {
    pub allow_registration: bool,
    pub default_user: Option<String>,
}

/// Blocking (Argon2): call from `spawn_blocking`. The gate check runs here,
/// on the single hash thread, so concurrent first registrations serialize
/// and cannot both pass the zero-users check.
pub fn register(
    db: &Db,
    username: &str,
    password: &str,
    policy: &RegistrationPolicy,
) -> Result<i64, AuthError> {
    validate_credentials(username, password, true)?;
    let existing = db.user_count()?;
    if existing > 0 && !policy.allow_registration {
        return Err(AuthError::RegistrationClosed);
    }
    if existing > 0 && policy.default_user.as_deref() == Some(username) {
        return Err(AuthError::RegistrationClosed);
    }
    let hash = hash_password(password)?;
    let user_id = db.insert_user(username, &hash)?;
    connectors::seed_for_user(db, user_id)?;
    Ok(user_id)
}

/// Blocking (Argon2): call from `spawn_blocking`.
pub fn login(db: &Db, username: &str, password: &str) -> DbResult<Option<i64>> {
    Ok(match db.user_credentials(username)? {
        Some((id, hash)) => verify_password(&hash, password).then_some(id),
        None => {
            verify_password(dummy_hash(), password);
            None
        }
    })
}

/// Returns the raw token for the cookie; only its hash is stored.
pub fn new_session(db: &Db, user_id: i64) -> DbResult<String> {
    let mut buf = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut buf);
    let token = hex::encode(buf);
    let expires_at = chrono::Utc::now().timestamp() + SESSION_TTL_SECS;
    db.insert_session(&hash_token(&token), user_id, expires_at)?;
    Ok(token)
}

pub fn user_from_token(db: &Db, token: &str) -> DbResult<Option<i64>> {
    db.user_from_token_hash(&hash_token(token))
}

pub fn end_session(db: &Db, token: &str) -> DbResult<()> {
    db.delete_session_hash(&hash_token(token))
}

/// Creates (or rotates) the user's API token. Only its hash is stored; the
/// raw token is returned once.
pub fn rotate_api_token(db: &Db, user_id: i64) -> DbResult<String> {
    let mut buf = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut buf);
    let token = hex::encode(buf);
    db.set_api_token_hash(user_id, &hash_token(&token))?;
    Ok(token)
}

pub fn user_from_api_token(db: &Db, token: &str) -> DbResult<Option<i64>> {
    db.user_from_api_token_hash(&hash_token(token))
}

/// One dedicated thread for all Argon2 work. Benchmark 2026-12-24: hashing
/// on Tokio's blocking pool retained a ~19MB allocator arena per thread
/// (58MB RSS after sequential logins). One thread reuses one arena, and
/// malloc_trim hands it back after each job. Jobs queue in order.
#[derive(Clone)]
pub struct HashWorker {
    sender: std::sync::mpsc::SyncSender<Box<dyn FnOnce() + Send>>,
}

impl HashWorker {
    pub fn spawn() -> Self {
        let (sender, receiver) =
            std::sync::mpsc::sync_channel::<Box<dyn FnOnce() + Send>>(HASH_QUEUE_CAPACITY);
        std::thread::Builder::new()
            .name("password-hash".into())
            .spawn(move || {
                while let Ok(job) = receiver.recv() {
                    job();
                    trim_allocator();
                }
            })
            .expect("spawn password hash thread");
        Self { sender }
    }

    pub async fn run<T, F>(&self, job: F) -> Result<T, AuthError>
    where
        T: Send + 'static,
        F: FnOnce() -> T + Send + 'static,
    {
        self.try_enqueue(job)?
            .await
            .map_err(|_| AuthError::Hash("hash worker stopped".into()))
    }

    /// Enqueues without blocking; a full queue sheds load as `QueueFull`.
    fn try_enqueue<T, F>(&self, job: F) -> Result<tokio::sync::oneshot::Receiver<T>, AuthError>
    where
        T: Send + 'static,
        F: FnOnce() -> T + Send + 'static,
    {
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.sender
            .try_send(Box::new(move || {
                let _ = tx.send(job());
            }))
            .map_err(|e| match e {
                std::sync::mpsc::TrySendError::Full(_) => AuthError::QueueFull,
                std::sync::mpsc::TrySendError::Disconnected(_) => {
                    AuthError::Hash("hash worker stopped".into())
                }
            })?;
        Ok(rx)
    }
}

/// In-memory sliding-window limiter for login/register attempts, checked
/// before hashing. Per username plus a global cap so rotating usernames
/// cannot flood the hash queue either.
#[derive(Debug)]
pub struct AuthLimiter {
    per_username: Mutex<HashMap<String, VecDeque<Instant>>>,
    global: Mutex<VecDeque<Instant>>,
    per_username_limit: usize,
    global_limit: usize,
    window: Duration,
}

impl AuthLimiter {
    pub fn new() -> Self {
        Self::with_limits(
            AUTH_ATTEMPTS_PER_USERNAME,
            AUTH_ATTEMPTS_GLOBAL,
            AUTH_ATTEMPT_WINDOW,
        )
    }

    fn with_limits(per_username_limit: usize, global_limit: usize, window: Duration) -> Self {
        Self {
            per_username: Mutex::new(HashMap::new()),
            global: Mutex::new(VecDeque::new()),
            per_username_limit,
            global_limit,
            window,
        }
    }

    /// Records an attempt; `Err(RateLimited)` when either cap is hit.
    /// Rejected attempts are not recorded, so the window can drain.
    pub fn check(&self, username: &str) -> Result<(), AuthError> {
        self.check_at(username, Instant::now())
    }

    fn check_at(&self, username: &str, now: Instant) -> Result<(), AuthError> {
        let cutoff = now.checked_sub(self.window).unwrap_or(now);
        let mut global = self.global.lock().unwrap_or_else(|e| e.into_inner());
        while global.front().is_some_and(|t| *t <= cutoff) {
            global.pop_front();
        }
        if global.len() >= self.global_limit {
            return Err(AuthError::RateLimited);
        }
        let mut per_username = self.per_username.lock().unwrap_or_else(|e| e.into_inner());
        // Bound the map itself: drop expired entries before it grows large.
        if per_username.len() >= 4096 && !per_username.contains_key(username) {
            per_username.retain(|_, attempts| {
                while attempts.front().is_some_and(|t| *t <= cutoff) {
                    attempts.pop_front();
                }
                !attempts.is_empty()
            });
            if per_username.len() >= 4096 {
                return Err(AuthError::RateLimited);
            }
        }
        let attempts = per_username.entry(username.to_string()).or_default();
        while attempts.front().is_some_and(|t| *t <= cutoff) {
            attempts.pop_front();
        }
        if attempts.len() >= self.per_username_limit {
            return Err(AuthError::RateLimited);
        }
        attempts.push_back(now);
        global.push_back(now);
        Ok(())
    }
}

impl Default for AuthLimiter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(target_os = "linux")]
fn trim_allocator() {
    unsafe extern "C" {
        fn malloc_trim(pad: usize) -> i32;
    }
    // SAFETY: glibc malloc_trim is thread-safe and takes a pad size.
    unsafe {
        malloc_trim(0);
    }
}

#[cfg(not(target_os = "linux"))]
fn trim_allocator() {}

#[cfg(test)]
mod worker_tests {
    use super::*;

    #[test]
    fn hash_queue_sheds_load_when_full() {
        let worker = HashWorker::spawn();
        let (started_tx, started_rx) = std::sync::mpsc::channel::<()>();
        let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
        let _blocking = worker
            .try_enqueue(move || {
                let _ = started_tx.send(());
                let _ = release_rx.recv();
            })
            .unwrap();
        started_rx.recv().unwrap();
        let mut queued = Vec::new();
        for _ in 0..HASH_QUEUE_CAPACITY {
            queued.push(worker.try_enqueue(|| 1).unwrap());
        }
        assert!(matches!(
            worker.try_enqueue(|| 1),
            Err(AuthError::QueueFull)
        ));
        release_tx.send(()).unwrap();
        drop(queued);
    }

    #[test]
    fn auth_limiter_caps_per_username_and_globally() {
        let limiter = AuthLimiter::with_limits(2, 3, Duration::from_secs(300));
        let now = Instant::now();
        assert!(limiter.check_at("alice", now).is_ok());
        assert!(limiter.check_at("alice", now).is_ok());
        assert!(matches!(
            limiter.check_at("alice", now),
            Err(AuthError::RateLimited)
        ));
        assert!(limiter.check_at("bob", now).is_ok());
        // Global cap of 3 reached across usernames.
        assert!(matches!(
            limiter.check_at("carol", now),
            Err(AuthError::RateLimited)
        ));
        // After the window passes, attempts are allowed again.
        let later = now + Duration::from_secs(301);
        assert!(limiter.check_at("alice", later).is_ok());
    }

    #[tokio::test]
    async fn hash_worker_runs_everything_on_one_thread() {
        let worker = HashWorker::spawn();
        let a = worker.run(|| std::thread::current().id()).await.unwrap();
        let b = worker.run(|| std::thread::current().id()).await.unwrap();
        assert_eq!(a, b);
        assert_ne!(a, std::thread::current().id());
    }
}
