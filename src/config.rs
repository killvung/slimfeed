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
    /// `FETCH_INTERVAL_SECS`: scheduled fetch period for all users.
    /// Default 1800 (30 minutes); 0 disables scheduled fetching.
    pub fetch_interval_secs: u64,
    /// `RETENTION_DAYS`: unsaved items older than this are pruned after a
    /// fetch. Default 90; 0 keeps everything.
    pub retention_days: u64,
    /// `DEFAULT_USER`: username whose feed is public at `/api/public/feed`
    /// and on the front page. Unset disables the public page.
    pub default_user: Option<String>,
    /// `ALLOW_REGISTRATION=1` keeps registration open after the first user.
    /// Default off: the first account registers, then registration closes.
    pub allow_registration: bool,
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
            fetch_interval_secs: parse_fetch_interval(env::var("FETCH_INTERVAL_SECS").ok()),
            retention_days: env::var("RETENTION_DAYS")
                .ok()
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or(90),
            default_user: env::var("DEFAULT_USER")
                .ok()
                .filter(|v| !v.trim().is_empty()),
            allow_registration: flag("ALLOW_REGISTRATION"),
        }
    }
}

fn flag(name: &str) -> bool {
    env::var(name).is_ok_and(|v| v == "1")
}

fn parse_fetch_interval(value: Option<String>) -> u64 {
    value.and_then(|v| v.trim().parse().ok()).unwrap_or(1800)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fetch_interval_defaults_and_parses() {
        assert_eq!(parse_fetch_interval(None), 1800);
        assert_eq!(parse_fetch_interval(Some("0".into())), 0);
        assert_eq!(parse_fetch_interval(Some(" 60 ".into())), 60);
        assert_eq!(parse_fetch_interval(Some("soon".into())), 1800);
    }
}
