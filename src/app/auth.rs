use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Form, Router};
use serde::Deserialize;

use super::html::{esc, page};
use super::session::{cookie_header, current_user, session_token, CLEAR_COOKIE};
use super::AppState;
use crate::auth::{self, AuthError};
use crate::error::AppError;

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(root))
        .route("/login", get(login_page).post(login_submit))
        .route("/register", get(register_page).post(register_submit))
        .route("/logout", post(logout))
}

async fn root(State(st): State<AppState>, headers: HeaderMap) -> Result<Response, AppError> {
    Ok(if current_user(&st, &headers)?.is_some() {
        Redirect::to("/dashboard").into_response()
    } else {
        Redirect::to("/login").into_response()
    })
}

async fn login_page() -> Html<String> {
    page(
        "Login",
        r#"<h1>Feed Aggregator</h1><form method="post" action="/login">
<label>Username <input name="username" required></label><br>
<label>Password <input name="password" type="password" required></label><br>
<button>Login</button></form><p>No account? <a href="/register">Register</a></p>"#
            .into(),
    )
}

async fn register_page() -> Html<String> {
    page(
        "Register",
        r#"<h1>Register</h1><form method="post" action="/register">
<label>Username <input name="username" required></label><br>
<label>Password (min 6) <input name="password" type="password" required></label><br>
<button>Register</button></form><p>Have account? <a href="/login">Login</a></p>"#
            .into(),
    )
}

#[derive(Deserialize)]
struct AuthForm {
    username: String,
    password: String,
}

fn logged_in(st: &AppState, token: &str) -> Response {
    (
        [(header::SET_COOKIE, cookie_header(token, st.cookie_secure))],
        Redirect::to("/dashboard"),
    )
        .into_response()
}

async fn login_submit(
    State(st): State<AppState>,
    Form(f): Form<AuthForm>,
) -> Result<Response, AppError> {
    let db = st.db.clone();
    let uid =
        tokio::task::spawn_blocking(move || auth::login(&db, &f.username, &f.password)).await??;
    Ok(match uid {
        Some(uid) => logged_in(&st, &auth::new_session(&st.db, uid)?),
        None => (
            StatusCode::UNAUTHORIZED,
            Html(page(
                "Login failed",
                "<h1>Invalid credentials</h1><a href=/login>Back</a>".into(),
            )),
        )
            .into_response(),
    })
}

async fn register_submit(
    State(st): State<AppState>,
    Form(f): Form<AuthForm>,
) -> Result<Response, AppError> {
    let db = st.db.clone();
    let res =
        tokio::task::spawn_blocking(move || auth::register(&db, &f.username, &f.password)).await?;
    Ok(match res {
        Ok(uid) => logged_in(&st, &auth::new_session(&st.db, uid)?),
        Err(AuthError::UsernameTaken) => (
            StatusCode::CONFLICT,
            Html(page(
                "Register",
                "<h1>Username taken</h1><a href=/login>Login</a>".into(),
            )),
        )
            .into_response(),
        Err(e @ AuthError::InvalidInput) => (
            StatusCode::BAD_REQUEST,
            Html(page(
                "Register",
                format!("<h1>{}</h1>", esc(&e.to_string())),
            )),
        )
            .into_response(),
        Err(e) => return Err(e.into()),
    })
}

async fn logout(State(st): State<AppState>, headers: HeaderMap) -> Result<Response, AppError> {
    if let Some(t) = session_token(&headers) {
        auth::end_session(&st.db, &t)?;
    }
    Ok((
        [(header::SET_COOKIE, CLEAR_COOKIE.to_string())],
        Redirect::to("/login"),
    )
        .into_response())
}
