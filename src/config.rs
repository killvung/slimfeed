use std::env;

pub struct Config {
    /// `DB_PATH`, default `feeds.db`.
    pub db_path: String,
    /// `HOST`, default `127.0.0.1`.
    pub host: String,
    /// `PORT`, default `3000`.
    pub port: u16,
    /// `ALLOW_PRIVATE_FETCH=1` lets connectors fetch loopback/private/link-local URLs.
    /// Only for trusted setups.
    pub allow_private_fetch: bool,
    /// `COOKIE_SECURE=1`. Opt-in only: browsers drop Secure cookies over plain-http localhost.
    pub cookie_secure: bool,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            db_path: env::var("DB_PATH").unwrap_or_else(|_| "feeds.db".into()),
            host: env::var("HOST").unwrap_or_else(|_| "127.0.0.1".into()),
            port: env::var("PORT")
                .ok()
                .and_then(|p| p.parse().ok())
                .unwrap_or(3000),
            allow_private_fetch: flag("ALLOW_PRIVATE_FETCH"),
            cookie_secure: flag("COOKIE_SECURE"),
        }
    }
}

fn flag(name: &str) -> bool {
    env::var(name).is_ok_and(|v| v == "1")
}
