use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Response;
use axum::Json;

use super::dto::{Credentials, ErrorBody, Me};
use crate::app::session::ApiUser;
use crate::app::AppState;
use crate::error::ApiError;

#[utoipa::path(
    post, path = "/api/auth/register", tag = "auth",
    request_body = Credentials,
    responses(
        (status = 201, description = "Registered and logged in; sets the session cookie", body = Me),
        (status = 400, description = "Empty username or password under 6 characters", body = ErrorBody),
        (status = 409, description = "Username taken", body = ErrorBody),
    )
)]
pub(super) async fn register(
    State(_st): State<AppState>,
    Json(_creds): Json<Credentials>,
) -> Result<Response, ApiError> {
    todo!()
}

#[utoipa::path(
    post, path = "/api/auth/login", tag = "auth",
    request_body = Credentials,
    responses(
        (status = 200, description = "Logged in; sets the session cookie", body = Me),
        (status = 401, description = "Invalid credentials", body = ErrorBody),
    )
)]
pub(super) async fn login(
    State(_st): State<AppState>,
    Json(_creds): Json<Credentials>,
) -> Result<Response, ApiError> {
    todo!()
}

#[utoipa::path(
    post, path = "/api/auth/logout", tag = "auth",
    responses((status = 204, description = "Session ended; clears the session cookie"))
)]
pub(super) async fn logout(
    State(_st): State<AppState>,
    _headers: HeaderMap,
) -> Result<Response, ApiError> {
    todo!()
}

#[utoipa::path(
    get, path = "/api/me", tag = "auth",
    responses(
        (status = 200, body = Me),
        (status = 401, description = "Not logged in", body = ErrorBody),
    )
)]
pub(super) async fn me(
    State(_st): State<AppState>,
    ApiUser(_uid): ApiUser,
) -> Result<Json<Me>, ApiError> {
    todo!()
}
