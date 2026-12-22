use std::collections::HashMap;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use serde::Deserialize;
use serde_json::json;

use super::html::page;
use super::session::{ApiUser, CurrentUser};
use super::AppState;
use crate::error::{ApiError, AppError};

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/connectors",
            get(|| async { Redirect::to("/dashboard#connectors") }),
        )
        .route("/connectors/{id}/toggle", post(toggle))
        .route("/connectors/{id}/config", post(set_config))
        .route("/api/connectors", get(api_connectors))
}

#[derive(Deserialize)]
struct ToggleForm {
    #[serde(default)]
    enabled: Option<String>,
}

async fn toggle(
    State(st): State<AppState>,
    CurrentUser(uid): CurrentUser,
    Path(id): Path<String>,
    Form(f): Form<ToggleForm>,
) -> Result<Response, AppError> {
    let enabled = matches!(f.enabled.as_deref(), Some("on") | Some("true") | Some("1"));
    st.db.set_enabled(uid, &id, enabled)?;
    Ok(Redirect::to("/dashboard#connectors").into_response())
}

#[derive(Deserialize)]
struct ConfigForm {
    config: String,
}

async fn set_config(
    State(st): State<AppState>,
    CurrentUser(uid): CurrentUser,
    Path(id): Path<String>,
    Form(f): Form<ConfigForm>,
) -> Result<Response, AppError> {
    Ok(match serde_json::from_str::<serde_json::Value>(&f.config) {
        Ok(v) => {
            st.db.set_config(uid, &id, v)?;
            Redirect::to("/dashboard#connectors").into_response()
        }
        Err(_) => (
            StatusCode::BAD_REQUEST,
            Html(page("Config", "<h1>Invalid JSON config</h1>".into())),
        )
            .into_response(),
    })
}

async fn api_connectors(
    State(st): State<AppState>,
    ApiUser(uid): ApiUser,
) -> Result<Response, ApiError> {
    let defs = crate::connectors::all();
    let defmap: HashMap<&str, &crate::connectors::ConnectorDef> =
        defs.iter().map(|d| (d.id, d)).collect();
    let out: Vec<_> = st
        .db
        .user_connectors(uid)?
        .iter()
        .map(|u| {
            let meta = defmap.get(u.connector_id.as_str());
            json!({
                "connector_id": u.connector_id,
                "enabled": u.enabled,
                "config": u.config,
                "name": meta.map(|m| m.name),
                "category": meta.map(|m| m.category),
                "engine": meta.map(|m| m.engine.as_str()),
                "description": meta.map(|m| m.description)
            })
        })
        .collect();
    Ok(Json(json!(out)).into_response())
}
