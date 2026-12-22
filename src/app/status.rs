use axum::extract::State;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::json;

use super::AppState;
use crate::connectors;
use crate::error::ApiError;

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/api/status", get(api_status))
}

async fn api_status(State(st): State<AppState>) -> Result<Response, ApiError> {
    let (items, users) = st.db.counts()?;
    Ok(Json(
        json!({"ok": true, "connectors": connectors::all().len(), "items": items, "users": users}),
    )
    .into_response())
}
