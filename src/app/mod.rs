mod auth;
mod connectors;
mod dashboard;
mod feed;
mod html;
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
    pub fn new(db_path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        Ok(Self {
            db: Arc::new(Db::open(db_path)?),
            client: reqwest::Client::builder()
                .user_agent("feed-aggregator/0.1 (local personal aggregator; axum)")
                .timeout(Duration::from_secs(20))
                .gzip(true)
                .build()?,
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
