use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Form, Router};
use serde::Deserialize;

use super::html::{esc, page};
use super::session::{cookie_header, current_user, session_token, CLEAR_COOKIE};
use super::AppState;

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(root))
        .route("/login", get(login_page).post(login_submit))
        .route("/register", get(register_page).post(register_submit))
        .route("/logout", post(logout))
}

async fn root(State(st): State<AppState>, headers: HeaderMap) -> Response {
    if current_user(&st, &headers).is_some() {
        Redirect::to("/dashboard").into_response()
    } else {
        Redirect::to("/login").into_response()
    }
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

async fn login_submit(State(st): State<AppState>, Form(f): Form<AuthForm>) -> Response {
    let db = st.db.clone();
    let uid = tokio::task::spawn_blocking(move || db.verify_user(&f.username, &f.password))
        .await
        .ok()
        .flatten();
    match uid {
        Some(uid) => {
            let token = st.db.create_session(uid);
            (
                [(header::SET_COOKIE, cookie_header(&token))],
                Redirect::to("/dashboard"),
            )
                .into_response()
        }
        None => (
            StatusCode::UNAUTHORIZED,
            Html(page(
                "Login failed",
                "<h1>Invalid credentials</h1><a href=/login>Back</a>".into(),
            )),
        )
            .into_response(),
    }
}

async fn register_submit(State(st): State<AppState>, Form(f): Form<AuthForm>) -> Response {
    let db = st.db.clone();
    let res = tokio::task::spawn_blocking(move || db.create_user(&f.username, &f.password))
        .await
        .unwrap_or_else(|e| Err(e.to_string()));
    match res {
        Ok(uid) => {
            let token = st.db.create_session(uid);
            (
                [(header::SET_COOKIE, cookie_header(&token))],
                Redirect::to("/dashboard"),
            )
                .into_response()
        }
        Err(e) if e == "username taken" => (
            StatusCode::CONFLICT,
            Html(page(
                "Register",
                "<h1>Username taken</h1><a href=/login>Login</a>".into(),
            )),
        )
            .into_response(),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Html(page("Register", format!("<h1>{}</h1>", esc(&e)))),
        )
            .into_response(),
    }
}

async fn logout(State(st): State<AppState>, headers: HeaderMap) -> Response {
    if let Some(t) = session_token(&headers) {
        st.db.delete_session(&t);
    }
    (
        [(header::SET_COOKIE, CLEAR_COOKIE.to_string())],
        Redirect::to("/login"),
    )
        .into_response()
}
