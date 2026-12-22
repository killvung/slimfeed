use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};
use axum::Json;
use serde_json::json;

use super::AppState;

pub(super) const CLEAR_COOKIE: &str = "session=; HttpOnly; Path=/; SameSite=Lax; Max-Age=0";

pub(super) fn session_token(headers: &HeaderMap) -> Option<String> {
    let cookie = headers.get(header::COOKIE)?.to_str().ok()?;
    cookie
        .split(';')
        .map(|p| p.trim())
        .find_map(|p| p.strip_prefix("session="))
        .map(|v| v.to_string())
}

pub(super) fn current_user(state: &AppState, headers: &HeaderMap) -> Option<i64> {
    session_token(headers).and_then(|t| state.db.user_from_token(&t))
}

pub(super) fn cookie_header(token: &str) -> String {
    // Opt-in only: browsers drop Secure cookies over plain-http localhost.
    let secure = if std::env::var("COOKIE_SECURE").is_ok_and(|v| v == "1") {
        "; Secure"
    } else {
        ""
    };
    format!("session={token}; HttpOnly; Path=/; SameSite=Lax; Max-Age=604800{secure}")
}

pub(super) struct CurrentUser(pub i64);

impl FromRequestParts<AppState> for CurrentUser {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        current_user(state, &parts.headers)
            .map(CurrentUser)
            .ok_or_else(|| Redirect::to("/login").into_response())
    }
}

pub(super) struct ApiUser(pub i64);

impl FromRequestParts<AppState> for ApiUser {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        current_user(state, &parts.headers)
            .map(ApiUser)
            .ok_or_else(|| {
                (
                    StatusCode::UNAUTHORIZED,
                    Json(json!({"error":"login required"})),
                )
                    .into_response()
            })
    }
}
