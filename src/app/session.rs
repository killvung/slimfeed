use axum::extract::{FromRequestParts, Request};
use axum::http::request::Parts;
use axum::http::{header, HeaderMap, Method};
use axum::middleware::Next;
use axum::response::Response;

use super::AppState;
use crate::db::DbResult;
use crate::error::ApiError;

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
    if let Some(t) = session_token(headers) {
        return crate::auth::user_from_token(&state.db, &t);
    }
    // API token for non-browser clients: Authorization: Bearer <token>
    if let Some(token) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
    {
        return crate::auth::user_from_api_token(&state.db, token.trim());
    }
    Ok(None)
}

pub(super) fn cookie_header(token: &str, secure: bool) -> String {
    let secure = if secure { "; Secure" } else { "" };
    format!("session={token}; HttpOnly; Path=/; SameSite=Lax; Max-Age=604800{secure}")
}

pub(super) struct ApiUser(pub i64);

impl FromRequestParts<AppState> for ApiUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        current_user(state, &parts.headers)?
            .map(ApiUser)
            .ok_or(ApiError::Unauthorized)
    }
}

/// Rejects state-changing `/api` requests sent by other sites. `SameSite=Lax` already
/// keeps the cookie off cross-site POSTs, but not off requests from sibling subdomains.
pub(super) async fn csrf_guard(req: Request, next: Next) -> Result<Response, ApiError> {
    let safe = matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS);
    if !safe && req.uri().path().starts_with("/api/") && is_cross_origin(&req) {
        return Err(ApiError::Forbidden);
    }
    Ok(next.run(req).await)
}

/// Requests without `Origin` or `Sec-Fetch-Site` (non-browser clients) count as same-origin.
fn is_cross_origin(req: &Request) -> bool {
    let headers = req.headers();
    if headers
        .get("sec-fetch-site")
        .is_some_and(|v| v.as_bytes().eq_ignore_ascii_case(b"cross-site"))
    {
        return true;
    }
    let Some(origin) = headers.get(header::ORIGIN) else {
        return false;
    };
    let origin_host = origin
        .to_str()
        .ok()
        .and_then(|o| o.split_once("://"))
        .map(|(_, rest)| rest.split('/').next().unwrap_or(rest));
    let host = headers
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .or_else(|| req.uri().authority().map(|a| a.as_str()));
    match (origin_host, host) {
        (Some(o), Some(h)) => !o.eq_ignore_ascii_case(h),
        _ => true,
    }
}
