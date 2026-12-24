use std::sync::OnceLock;

use argon2::password_hash::{
    rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString,
};
use argon2::Argon2;
use rand::RngCore;
use sha2::{Digest, Sha256};

use crate::connectors;
use crate::db::{Db, DbError, DbResult};

const SESSION_TTL_SECS: i64 = 7 * 86400;

#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("username required, password >= 6 chars")]
    InvalidInput,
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
pub fn register(db: &Db, username: &str, password: &str) -> Result<i64, AuthError> {
    if username.trim().is_empty() || password.len() < 6 {
        return Err(AuthError::InvalidInput);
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
