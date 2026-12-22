use std::collections::HashMap;

use axum::extract::{Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::json;

use super::session::{ApiUser, CurrentUser};
use super::AppState;
use crate::error::{ApiError, AppError};
use crate::fetcher;

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/fetch", post(fetch_all))
        .route("/api/feed", get(api_feed))
}

async fn fetch_all(
    State(st): State<AppState>,
    CurrentUser(uid): CurrentUser,
) -> Result<Response, AppError> {
    let summary = fetcher::fetch_all(&st.db, &st.client, uid).await?.summary();
    Ok(Redirect::to(&format!("/dashboard?msg={}", percent_encode(&summary))).into_response())
}

fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

async fn api_feed(
    State(st): State<AppState>,
    ApiUser(uid): ApiUser,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, ApiError> {
    let limit: usize = q
        .get("limit")
        .and_then(|v| v.parse().ok())
        .unwrap_or(50)
        .min(500);
    let items: Vec<_> = st
        .db
        .feed_for_user(uid, limit)?
        .iter()
        .map(|i| {
            json!({
        "source_id": i.source_id, "external_id": i.external_id, "title": i.title, "url": i.url,
        "author": i.author, "body": i.body, "published_at": i.published_at})
        })
        .collect();
    Ok(Json(json!(items)).into_response())
}
