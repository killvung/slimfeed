pub(crate) mod api;
mod session;
mod status;
mod web;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use std::time::Instant;

use axum::extract::{DefaultBodyLimit, Request};
use axum::http::header::{HeaderName, HeaderValue};
use axum::middleware::Next;
use axum::response::Response;
use axum::routing::get;
use axum::{Json, Router};
use tower_http::trace::{MakeSpan, TraceLayer};

use crate::config::Config;
use crate::db::Db;

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Db>,
    pub client: reqwest::Client,
    pub cookie_secure: bool,
    /// Dedicated Argon2 thread; see `auth::HashWorker`.
    pub hash_worker: crate::auth::HashWorker,
    /// Login/register attempt limiter, checked before hashing.
    pub auth_limiter: Arc<crate::auth::AuthLimiter>,
    pub retention_days: u64,
    pub default_user: Option<String>,
    /// `ALLOW_REGISTRATION=1`: registration stays open after the first user.
    pub allow_registration: bool,
    /// Minimum seconds between manual fetches per user. Scheduled fetch
    /// is unaffected. Tests may set 0.
    pub fetch_cooldown_secs: u64,
    last_manual_fetch: Arc<Mutex<HashMap<i64, Instant>>>,
    /// Global bound on simultaneous upstream fetches, shared by manual
    /// fetch, scheduled fetch, discover, and preview. 4 permits: each
    /// in-flight fetch can hold a 2MB body plus parse tree.
    pub fetch_semaphore: Arc<tokio::sync::Semaphore>,
}

impl AppState {
    pub fn from_config(cfg: &Config) -> Result<Self, Box<dyn std::error::Error>> {
        Self::build(
            &cfg.db_path,
            cfg.allow_private_fetch,
            cfg.cookie_secure,
            cfg.retention_days,
            cfg.default_user.clone(),
            cfg.allow_registration,
        )
    }

    /// Uses `db_path` with the remaining settings from [`Config::from_env`].
    /// Outbound fetches are limited to public addresses unless `ALLOW_PRIVATE_FETCH=1`.
    pub fn new(db_path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let cfg = Config::from_env();
        Self::build(
            db_path,
            cfg.allow_private_fetch,
            cfg.cookie_secure,
            cfg.retention_days,
            cfg.default_user.clone(),
            cfg.allow_registration,
        )
    }

    /// Lets connectors fetch loopback/private/link-local URLs. Only for trusted setups.
    pub fn new_allow_private(db_path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        Self::build(
            db_path,
            true,
            Config::from_env().cookie_secure,
            90,
            None,
            false,
        )
    }

    fn build(
        db_path: &str,
        allow_private: bool,
        cookie_secure: bool,
        retention_days: u64,
        default_user: Option<String>,
        allow_registration: bool,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let mut builder = reqwest::Client::builder()
            .user_agent("slimfeed/0.1 (local personal feed reader; axum)")
            .timeout(Duration::from_secs(20))
            .gzip(true);
        if !allow_private {
            builder = crate::net::public_only(builder);
        }
        Ok(Self {
            db: Arc::new(Db::open(db_path)?),
            client: builder.build()?,
            cookie_secure,
            hash_worker: crate::auth::HashWorker::spawn(),
            auth_limiter: Arc::new(crate::auth::AuthLimiter::new()),
            retention_days,
            default_user,
            allow_registration,
            fetch_cooldown_secs: 30,
            last_manual_fetch: Arc::new(Mutex::new(HashMap::new())),
            fetch_semaphore: Arc::new(tokio::sync::Semaphore::new(4)),
        })
    }
}

impl AppState {
    /// Records a manual fetch attempt; false when the user is still inside
    /// the cooldown window. The attempt counts even if the fetch fails, so
    /// retry spam is bounded too.
    pub fn try_begin_manual_fetch(&self, user_id: i64) -> bool {
        if self.fetch_cooldown_secs == 0 {
            return true;
        }
        let now = Instant::now();
        let mut last = self
            .last_manual_fetch
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let Some(prev) = last.get(&user_id) {
            if now.duration_since(*prev) < Duration::from_secs(self.fetch_cooldown_secs) {
                return false;
            }
        }
        last.insert(user_id, now);
        true
    }
}

pub fn router(state: AppState) -> Router {
    let (api, spec) = api::router().split_for_parts();
    api.route("/api/openapi.json", get(move || async move { Json(spec) }))
        .merge(status::routes())
        .fallback(web::spa)
        .layer(axum::middleware::from_fn(auth_body_limit))
        .layer(DefaultBodyLimit::max(1024 * 1024))
        .layer(axum::middleware::from_fn(session::csrf_guard))
        .layer(TraceLayer::new_for_http().make_span_with(PathOnlyMakeSpan))
        .layer(axum::middleware::from_fn(security_headers))
        .with_state(state)
}

/// Auth bodies are two short strings; cap them far below the global limit
/// so credential floods cannot make the server buffer megabytes per attempt.
/// The global 1MB limit still covers OPML import.
async fn auth_body_limit(mut req: Request, next: Next) -> Response {
    if req.uri().path().starts_with("/api/auth/") {
        DefaultBodyLimit::max(16 * 1024).apply(&mut req);
    }
    next.run(req).await
}

/// Trace span with method and path only. The tower-http default records
/// the full URI, which would write feed tokens and search terms from
/// query strings into the logs on every request.
#[derive(Debug, Clone, Copy)]
struct PathOnlyMakeSpan;

impl<B> MakeSpan<B> for PathOnlyMakeSpan {
    fn make_span(&mut self, request: &Request<B>) -> tracing::Span {
        tracing::info_span!(
            "request",
            method = %request.method(),
            path = %request.uri().path(),
        )
    }
}

/// The OpenAPI document for the `/api` routes.
pub fn openapi() -> utoipa::openapi::OpenApi {
    api::router().into_openapi()
}

/// Baseline response headers on every route, API and SPA alike.
/// `script-src` keeps `'unsafe-inline'` because the SvelteKit bootstrap is an
/// inline script; everything else is same-origin.
async fn security_headers(req: Request, next: Next) -> Response {
    let mut res = next.run(req).await;
    let headers = res.headers_mut();
    for (name, value) in [
        (
            "content-security-policy",
            "default-src 'self'; script-src 'self' 'unsafe-inline'; \
             style-src 'self' 'unsafe-inline'; img-src 'self' data: https:; \
             connect-src 'self'; frame-ancestors 'none'; base-uri 'self'; \
             form-action 'self'",
        ),
        ("x-content-type-options", "nosniff"),
        ("x-frame-options", "DENY"),
        ("referrer-policy", "same-origin"),
    ] {
        headers.insert(
            HeaderName::from_static(name),
            HeaderValue::from_static(value),
        );
    }
    res
}

#[cfg(test)]
mod trace_tests {
    use super::*;

    #[derive(Clone, Default)]
    struct Capture(Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for Capture {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Capture {
        type Writer = Self;
        fn make_writer(&'a self) -> Self::Writer {
            self.clone()
        }
    }

    #[test]
    fn trace_span_records_path_without_query_string() {
        let capture = Capture::default();
        let subscriber = tracing_subscriber::fmt()
            .with_writer(capture.clone())
            .with_max_level(tracing::Level::INFO)
            .finish();
        let req = axum::http::Request::builder()
            .method("GET")
            .uri("/api/feed.xml?credential=secretvalue")
            .body(())
            .unwrap();
        tracing::subscriber::with_default(subscriber, || {
            let span = PathOnlyMakeSpan.make_span(&req);
            let _enter = span.enter();
            tracing::info!("inside request");
        });
        let out = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
        assert!(out.contains("/api/feed.xml"), "path missing: {out}");
        assert!(
            !out.contains("secretvalue"),
            "query string leaked into logs: {out}"
        );
    }
}
