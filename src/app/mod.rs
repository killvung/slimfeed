mod auth;
mod connectors;
mod dashboard;
mod feed;
pub(crate) mod html;
mod session;
mod status;

use std::sync::Arc;
use std::time::Duration;

use axum::Router;

use crate::db::Db;

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Db>,
    pub client: reqwest::Client,
}

impl AppState {
    /// Outbound fetches are limited to public addresses unless `ALLOW_PRIVATE_FETCH=1`.
    pub fn new(db_path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let allow_private = std::env::var("ALLOW_PRIVATE_FETCH").is_ok_and(|v| v == "1");
        Self::build(db_path, allow_private)
    }

    /// Lets connectors fetch loopback/private/link-local URLs. Only for trusted setups.
    pub fn new_allow_private(db_path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        Self::build(db_path, true)
    }

    fn build(db_path: &str, allow_private: bool) -> Result<Self, Box<dyn std::error::Error>> {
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
        })
    }
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .merge(auth::routes())
        .merge(dashboard::routes())
        .merge(connectors::routes())
        .merge(feed::routes())
        .merge(status::routes())
        .with_state(state)
}
