use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};
use axum::Json;
use serde_json::json;

use super::AppState;
use crate::db::DbResult;
use crate::error::{ApiError, AppError};

pub(super) const CLEAR_COOKIE: &str = "session=; HttpOnly; Path=/; SameSite=Lax; Max-Age=0";

pub(super) fn session_token(headers: &HeaderMap) -> Option<String> {
    let cookie = headers.get(header::COOKIE)?.to_str().ok()?;
    cookie
        .split(';')
        .map(|p| p.trim())
        .find_map(|p| p.strip_prefix("session="))
        .map(|v| v.to_string())
}

pub(super) fn current_user(state: &AppState, headers: &HeaderMap) -> DbResult<Option<i64>> {
    match session_token(headers) {
        Some(t) => crate::auth::user_from_token(&state.db, &t),
        None => Ok(None),
    }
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
        match current_user(state, &parts.headers) {
            Ok(Some(uid)) => Ok(CurrentUser(uid)),
            Ok(None) => Err(Redirect::to("/login").into_response()),
            Err(e) => Err(AppError::from(e).into_response()),
        }
    }
}

pub(super) struct ApiUser(pub i64);

impl FromRequestParts<AppState> for ApiUser {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        match current_user(state, &parts.headers) {
            Ok(Some(uid)) => Ok(ApiUser(uid)),
            Ok(None) => Err((
                StatusCode::UNAUTHORIZED,
                Json(json!({"error":"login required"})),
            )
                .into_response()),
            Err(e) => Err(ApiError::from(e).into_response()),
        }
    }
}
