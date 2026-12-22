pub(crate) mod api;
mod session;
mod status;
mod web;

use std::sync::Arc;
use std::time::Duration;

use axum::routing::get;
use axum::{Json, Router};
use tower_http::trace::TraceLayer;

use crate::config::Config;
use crate::db::Db;

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Db>,
    pub client: reqwest::Client,
    pub cookie_secure: bool,
}

impl AppState {
    pub fn from_config(cfg: &Config) -> Result<Self, Box<dyn std::error::Error>> {
        Self::build(&cfg.db_path, cfg.allow_private_fetch, cfg.cookie_secure)
    }

    /// Uses `db_path` with the remaining settings from [`Config::from_env`].
    /// Outbound fetches are limited to public addresses unless `ALLOW_PRIVATE_FETCH=1`.
    pub fn new(db_path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let cfg = Config::from_env();
        Self::build(db_path, cfg.allow_private_fetch, cfg.cookie_secure)
    }

    /// Lets connectors fetch loopback/private/link-local URLs. Only for trusted setups.
    pub fn new_allow_private(db_path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        Self::build(db_path, true, Config::from_env().cookie_secure)
    }

    fn build(
        db_path: &str,
        allow_private: bool,
        cookie_secure: bool,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let mut builder = reqwest::Client::builder()
            .user_agent("feed-aggregator/0.1 (local personal aggregator; axum)")
            .timeout(Duration::from_secs(20))
            .gzip(true);
        if !allow_private {
            builder = crate::net::public_only(builder);
        }
        Ok(Self {
            db: Arc::new(Db::open(db_path)?),
            client: builder.build()?,
            cookie_secure,
        })
    }
}

pub fn router(state: AppState) -> Router {
    let (api, spec) = api::router().split_for_parts();
    api.route("/api/openapi.json", get(move || async move { Json(spec) }))
        .merge(status::routes())
        .fallback(web::spa)
        .layer(axum::middleware::from_fn(session::csrf_guard))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

/// The OpenAPI document for the `/api` routes.
pub fn openapi() -> utoipa::openapi::OpenApi {
    api::router().into_openapi()
}
