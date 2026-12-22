use std::collections::HashMap;
use std::time::Duration;

use axum::extract::{Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures::future::join_all;
use serde_json::json;

use super::session::{ApiUser, CurrentUser};
use super::AppState;
use crate::connectors;

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/fetch", post(fetch_all))
        .route("/api/feed", get(api_feed))
}

async fn fetch_all(State(st): State<AppState>, CurrentUser(uid): CurrentUser) -> Response {
    let defs = connectors::all();
    let defmap: HashMap<&str, &connectors::ConnectorDef> = defs.iter().map(|d| (d.id, d)).collect();
    let mut futs = vec![];
    for uc in st.db.user_connectors(uid).into_iter().filter(|u| u.enabled) {
        if let Some(def) = defmap.get(uc.connector_id.as_str()) {
            let client = st.client.clone();
            let cfg = uc.config.clone();
            let id = uc.connector_id.clone();
            futs.push(async move {
                let r = tokio::time::timeout(
                    Duration::from_secs(20),
                    connectors::fetch_one(&client, def, &cfg, 20),
                )
                .await;
                (id, r)
            });
        }
    }
    let results = join_all(futs).await;
    let mut parts = vec![];
    for (id, r) in results {
        match r {
            Ok(Ok(items)) => {
                let n = st.db.upsert_items(uid, &id, &items);
                parts.push(format!("{id}:{n}"));
            }
            Ok(Err(e)) => parts.push(format!("{id}:ERROR {e}")),
            Err(_) => parts.push(format!("{id}:ERROR timeout")),
        }
    }
    let summary = if parts.is_empty() {
        "no connectors enabled".to_string()
    } else {
        parts.join(" ")
    };
    st.db.record_fetch(uid, &summary);
    Redirect::to(&format!("/dashboard?msg={}", percent_encode(&summary))).into_response()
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
) -> Response {
    let limit: usize = q
        .get("limit")
        .and_then(|v| v.parse().ok())
        .unwrap_or(50)
        .min(500);
    let items: Vec<_> = st
        .db
        .feed_for_user(uid, limit)
        .iter()
        .map(|i| {
            json!({
        "source_id": i.source_id, "external_id": i.external_id, "title": i.title, "url": i.url,
        "author": i.author, "body": i.body, "published_at": i.published_at})
        })
        .collect();
    Json(json!(items)).into_response()
}
