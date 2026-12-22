use std::collections::HashMap;

use axum::extract::{Query, State};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;

use super::html::{esc, page};
use super::session::CurrentUser;
use super::AppState;
use crate::connectors::{self, ConnectorDef};
use crate::db::{ItemRow, UserConnector};
use crate::error::AppError;

pub(super) fn routes() -> Router<AppState> {
    Router::new().route("/dashboard", get(dashboard))
}

async fn dashboard(
    State(st): State<AppState>,
    CurrentUser(uid): CurrentUser,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, AppError> {
    let username = st.db.username(uid)?.unwrap_or_default();
    let connectors_html =
        render_connectors(&connectors::all(), &connectors::for_user(&st.db, uid)?);
    let feed_html = render_feed(&st.db.feed_for_user(uid, 100)?);

    let msg = q
        .get("msg")
        .map(|m| format!("<p><b>{}</b></p>", esc(m)))
        .unwrap_or_default();
    let body = format!(
        r#"<h1>Dashboard — {}</h1>{}
<form method="post" action="/fetch"><button>Fetch now (all enabled connectors)</button></form>
<form method="post" action="/logout" style="display:inline"><button>Logout</button></form>
<h2 id="connectors">Your connectors</h2>{}
<h2>Aggregated feed</h2>{}"#,
        esc(&username),
        msg,
        connectors_html,
        feed_html
    );
    Ok(page("Dashboard", body).into_response())
}

fn render_connectors(defs: &[ConnectorDef], ucs: &[UserConnector]) -> String {
    let ucmap: HashMap<&str, &UserConnector> =
        ucs.iter().map(|u| (u.connector_id.as_str(), u)).collect();

    let mut html = String::new();
    for d in defs {
        let (enabled, cfg) = ucmap
            .get(d.id)
            .map(|u| (u.enabled, u.config.clone()))
            .unwrap_or((false, d.default_config.clone()));
        html.push_str(&format!(
            r#"<div class="card"><b>{}</b> <span class="meta">[{}] {}</span><br>
<form method="post" action="/connectors/{}/toggle"><label><input type="checkbox" name="enabled" {}> enabled</label> <button>Save toggle</button></form>
<form method="post" action="/connectors/{}/config"><input name="config" value="{}"> <button>Save config (JSON)</button></form>
<span class="meta">{}</span></div>"#,
            esc(d.name),
            esc(d.category),
            esc(d.engine.as_str()),
            d.id,
            if enabled { "checked" } else { "" },
            d.id,
            esc(&cfg.to_string()),
            esc(d.description)
        ));
    }
    html
}

fn render_feed(items: &[ItemRow]) -> String {
    let mut html = String::new();
    for it in items {
        let url = it.url.trim();
        let title = if is_web_url(url) {
            format!(
                "<a href=\"{}\" rel=\"noopener noreferrer\">{}</a>",
                esc(url),
                esc(&it.title)
            )
        } else {
            esc(&it.title)
        };
        html.push_str(&format!(
            "<div class=card>{} <span class=meta>[{}] {} {}</span>{}</div>",
            title,
            esc(&it.source_id),
            esc(it.author.as_deref().unwrap_or("")),
            esc(it.published_at.as_deref().unwrap_or("")),
            it.body
                .as_ref()
                .map(|b| format!("<br>{}", esc(&b.chars().take(280).collect::<String>())))
                .unwrap_or_default()
        ));
    }
    if html.is_empty() {
        html = "<p>No items yet — press Fetch now.</p>".into();
    }
    html
}

fn is_web_url(url: &str) -> bool {
    let u = url.to_ascii_lowercase();
    u.starts_with("http://") || u.starts_with("https://")
}
