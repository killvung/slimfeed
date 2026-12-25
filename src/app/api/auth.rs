use axum::extract::rejection::JsonRejection;
use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;

use super::dto::{Credentials, ErrorBody, Me};
use crate::app::session::{cookie_header, session_token, ApiUser, CLEAR_COOKIE};
use crate::app::AppState;
use crate::auth;
use crate::error::ApiError;

fn logged_in(
    st: &AppState,
    status: StatusCode,
    uid: i64,
    username: String,
) -> Result<Response, ApiError> {
    let token = auth::new_session(&st.db, uid)?;
    Ok((
        status,
        [(header::SET_COOKIE, cookie_header(&token, st.cookie_secure))],
        Json(Me { username }),
    )
        .into_response())
}

#[utoipa::path(
    post, path = "/api/auth/register", tag = "auth",
    request_body = Credentials,
    responses(
        (status = 201, description = "Registered and logged in; sets the session cookie", body = Me),
        (status = 400, description = "Empty username or password under 12 characters", body = ErrorBody),
        (status = 403, description = "Registration is closed", body = ErrorBody),
        (status = 409, description = "Username taken", body = ErrorBody),
        (status = 429, description = "Too many authentication attempts", body = ErrorBody),
    )
)]
pub(super) async fn register(
    State(st): State<AppState>,
    creds: Result<Json<Credentials>, JsonRejection>,
) -> Result<Response, ApiError> {
    let Json(Credentials { username, password }) = creds?;
    auth::validate_credentials(&username, &password, true)?;
    st.auth_limiter.check(&username)?;
    let db = st.db.clone();
    let name = username.clone();
    // Queue on the dedicated hash thread instead of allocating another arena.
    let policy = auth::RegistrationPolicy {
        allow_registration: st.allow_registration,
        default_user: st.default_user.clone(),
    };
    let uid = st
        .hash_worker
        .run(move || auth::register(&db, &name, &password, &policy))
        .await??;
    logged_in(&st, StatusCode::CREATED, uid, username)
}

#[utoipa::path(
    post, path = "/api/auth/login", tag = "auth",
    request_body = Credentials,
    responses(
        (status = 200, description = "Logged in; sets the session cookie", body = Me),
        (status = 401, description = "Invalid credentials", body = ErrorBody),
        (status = 429, description = "Too many authentication attempts", body = ErrorBody),
    )
)]
pub(super) async fn login(
    State(st): State<AppState>,
    creds: Result<Json<Credentials>, JsonRejection>,
) -> Result<Response, ApiError> {
    let Json(Credentials { username, password }) = creds?;
    auth::validate_credentials(&username, &password, false)?;
    st.auth_limiter.check(&username)?;
    let db = st.db.clone();
    let name = username.clone();
    let uid = st
        .hash_worker
        .run(move || auth::login(&db, &name, &password))
        .await??;
    match uid {
        Some(uid) => logged_in(&st, StatusCode::OK, uid, username),
        None => Ok((
            StatusCode::UNAUTHORIZED,
            Json(ErrorBody {
                error: "invalid credentials".into(),
            }),
        )
            .into_response()),
    }
}

#[utoipa::path(
    post, path = "/api/auth/logout", tag = "auth",
    responses((status = 204, description = "Session ended; clears the session cookie"))
)]
pub(super) async fn logout(
    State(st): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    if let Some(t) = session_token(&headers) {
        auth::end_session(&st.db, &t)?;
    }
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, CLEAR_COOKIE)]).into_response())
}

#[utoipa::path(
    get, path = "/api/me", tag = "auth",
    responses(
        (status = 200, body = Me),
        (status = 401, description = "Not logged in", body = ErrorBody),
    )
)]
pub(super) async fn me(
    State(st): State<AppState>,
    ApiUser(uid): ApiUser,
) -> Result<Json<Me>, ApiError> {
    let username = st.db.username(uid)?.ok_or(ApiError::Unauthorized)?;
    Ok(Json(Me { username }))
}
