use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;

use super::dto::{
    Connector, ConnectorConfigField, ConnectorCreate, ConnectorPatch, DiscoverRequest,
    DiscoverResult, ErrorBody, FeedCandidate, OpmlImport, OpmlImportResult, PreviewItem,
    PreviewResult,
};
use crate::app::session::ApiUser;
use crate::app::AppState;
use crate::connectors::{self, ConnectorDef};
use crate::db::{DbResult, UserConnector};
use crate::error::ApiError;

/// Per-user cap on user-defined connector instances.
const MAX_INSTANCES: usize = 200;
/// Entries accepted in one OPML import request.
const MAX_OPML_ENTRIES: usize = 500;

/// The user's connectors: built-ins in registry order, then user-defined
/// instances in creation order. Rows whose connector left the registry are
/// skipped.
fn user_connectors(st: &AppState, uid: i64) -> DbResult<Vec<Connector>> {
    let defs = connectors::all();
    let rows = connectors::for_user(&st.db, uid)?;
    let mut out = Vec::new();
    for def in &defs {
        if let Some(uc) = rows
            .iter()
            .find(|uc| uc.instance_of.is_none() && uc.connector_id == def.id)
        {
            out.push(connector(def, uc));
        }
    }
    for uc in rows.iter().filter(|uc| uc.instance_of.is_some()) {
        if let Some(def) = connectors::def_for(&defs, uc) {
            out.push(connector(def, uc));
        }
    }
    Ok(out)
}

fn connector(def: &ConnectorDef, uc: &UserConnector) -> Connector {
    Connector {
        connector_id: uc.connector_id.clone(),
        name: uc.name.clone().unwrap_or_else(|| def.name.to_string()),
        category: def.category.to_string(),
        engine: def.engine.as_str().to_string(),
        description: def.description.to_string(),
        enabled: uc.enabled,
        config: uc.config.clone(),
        config_fields: def
            .config_fields
            .iter()
            .map(ConnectorConfigField::from)
            .collect(),
        instance_of: uc.instance_of.clone(),
        last_fetch_at: uc.last_fetch_at,
        last_success_at: uc.last_success_at,
        last_error: uc.last_error.clone(),
        consecutive_failures: uc.consecutive_failures,
    }
}

fn validate_name(name: &str) -> Result<String, ApiError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(ApiError::BadRequest(
            "name must be 1 to 80 characters".into(),
        ));
    }
    Ok(name.to_string())
}

#[utoipa::path(
    get, path = "/api/connectors", tag = "connectors",
    responses(
        (status = 200, body = Vec<Connector>),
        (status = 401, description = "Not logged in", body = ErrorBody),
    )
)]
pub(super) async fn list(
    State(st): State<AppState>,
    ApiUser(uid): ApiUser,
) -> Result<Json<Vec<Connector>>, ApiError> {
    Ok(Json(user_connectors(&st, uid)?))
}

#[utoipa::path(
    post, path = "/api/connectors", tag = "connectors",
    request_body = ConnectorCreate,
    responses(
        (status = 201, description = "The created instance", body = Connector),
        (status = 400, description = "Invalid name or config", body = ErrorBody),
        (status = 401, description = "Not logged in", body = ErrorBody),
        (status = 404, description = "Unknown connector", body = ErrorBody),
    )
)]
pub(super) async fn create(
    State(st): State<AppState>,
    ApiUser(uid): ApiUser,
    body: Result<Json<ConnectorCreate>, JsonRejection>,
) -> Result<(StatusCode, Json<Connector>), ApiError> {
    let Json(body) = body?;
    let defs = connectors::all();
    let Some(def) = defs.iter().find(|d| d.id == body.connector_id) else {
        return Err(ApiError::NotFound);
    };
    if def.config_fields.is_empty() {
        return Err(ApiError::BadRequest(format!(
            "{} has no settings to instance",
            def.name
        )));
    }
    let name = validate_name(&body.name)?;
    connectors::validate_config(def, &body.config).map_err(ApiError::BadRequest)?;
    let rows = connectors::for_user(&st.db, uid)?;
    if rows.iter().filter(|uc| uc.instance_of.is_some()).count() >= MAX_INSTANCES {
        return Err(ApiError::BadRequest(format!(
            "instance limit reached ({MAX_INSTANCES} per user)"
        )));
    }
    let existing: Vec<String> = rows.into_iter().map(|uc| uc.connector_id).collect();
    let id = connectors::instance_id(def.id, &name, &existing);
    st.db
        .create_instance(uid, &id, def.id, &name, &body.config)?;
    let created = user_connectors(&st, uid)?
        .into_iter()
        .find(|c| c.connector_id == id)
        .ok_or(ApiError::NotFound)?;
    Ok((StatusCode::CREATED, Json(created)))
}

#[utoipa::path(
    patch, path = "/api/connectors/{id}", tag = "connectors",
    params(("id" = String, Path, description = "Connector or instance id")),
    request_body = ConnectorPatch,
    responses(
        (status = 200, description = "The updated connector", body = Connector),
        (status = 400, description = "Malformed body", body = ErrorBody),
        (status = 401, description = "Not logged in", body = ErrorBody),
        (status = 404, description = "Unknown connector", body = ErrorBody),
    )
)]
pub(super) async fn update(
    State(st): State<AppState>,
    ApiUser(uid): ApiUser,
    Path(id): Path<String>,
    patch: Result<Json<ConnectorPatch>, JsonRejection>,
) -> Result<Json<Connector>, ApiError> {
    let defs = connectors::all();
    let rows = connectors::for_user(&st.db, uid)?;
    let Some(uc) = rows.iter().find(|uc| uc.connector_id == id) else {
        return Err(ApiError::NotFound);
    };
    let Some(def) = connectors::def_for(&defs, uc) else {
        return Err(ApiError::NotFound);
    };
    let is_instance = uc.instance_of.is_some();
    let Json(patch) = patch?;
    if let Some(config) = &patch.config {
        connectors::validate_config(def, config).map_err(ApiError::BadRequest)?;
    }
    let name = match &patch.name {
        Some(name) => {
            if !is_instance {
                return Err(ApiError::BadRequest(
                    "only user-defined instances can be renamed".into(),
                ));
            }
            Some(validate_name(name)?)
        }
        None => None,
    };
    if let Some(enabled) = patch.enabled {
        st.db.set_enabled(uid, &id, enabled)?;
    }
    if let Some(config) = patch.config {
        st.db.set_config(uid, &id, config)?;
    }
    if let Some(name) = name {
        st.db.set_name(uid, &id, &name)?;
    }
    user_connectors(&st, uid)?
        .into_iter()
        .find(|c| c.connector_id == id)
        .map(Json)
        .ok_or(ApiError::NotFound)
}

#[utoipa::path(
    delete, path = "/api/connectors/{id}", tag = "connectors",
    params(("id" = String, Path, description = "Instance id")),
    responses(
        (status = 204, description = "Instance deleted"),
        (status = 400, description = "Built-in connectors cannot be deleted", body = ErrorBody),
        (status = 401, description = "Not logged in", body = ErrorBody),
        (status = 404, description = "Unknown connector", body = ErrorBody),
    )
)]
pub(super) async fn delete(
    State(st): State<AppState>,
    ApiUser(uid): ApiUser,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let rows = connectors::for_user(&st.db, uid)?;
    let Some(uc) = rows.iter().find(|uc| uc.connector_id == id) else {
        return Err(ApiError::NotFound);
    };
    if uc.instance_of.is_none() {
        return Err(ApiError::BadRequest(
            "built-in connectors cannot be deleted; disable it instead".into(),
        ));
    }
    st.db.delete_instance(uid, &id)?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post, path = "/api/connectors/import/opml", tag = "connectors",
    request_body = OpmlImport,
    responses(
        (status = 200, description = "Import counts", body = OpmlImportResult),
        (status = 400, description = "Not an OPML document", body = ErrorBody),
        (status = 401, description = "Not logged in", body = ErrorBody),
    )
)]
pub(super) async fn import_opml(
    State(st): State<AppState>,
    ApiUser(uid): ApiUser,
    body: Result<Json<OpmlImport>, JsonRejection>,
) -> Result<Json<OpmlImportResult>, ApiError> {
    let Json(body) = body?;
    let entries = crate::opml::parse_opml(&body.opml).map_err(ApiError::BadRequest)?;
    if entries.len() > MAX_OPML_ENTRIES {
        return Err(ApiError::BadRequest(format!(
            "OPML import is limited to {MAX_OPML_ENTRIES} entries per request"
        )));
    }
    let defs = connectors::all();
    let rss_def = defs
        .iter()
        .find(|d| d.id == "custom_rss")
        .expect("custom_rss is in the registry");
    let rows = connectors::for_user(&st.db, uid)?;
    let mut known_urls: std::collections::HashSet<String> = rows
        .iter()
        .filter(|uc| {
            connectors::def_for(&defs, uc).is_some_and(|d| d.engine == connectors::Engine::Rss)
        })
        .filter_map(|uc| {
            uc.config
                .get("url")
                .and_then(|u| u.as_str())
                .map(str::to_string)
        })
        .collect();
    let mut existing_ids: Vec<String> = rows.iter().map(|uc| uc.connector_id.clone()).collect();
    let current_instances = rows.iter().filter(|uc| uc.instance_of.is_some()).count();
    let (mut created, mut skipped, mut invalid) = (0, 0, 0);
    let mut to_create: Vec<(String, String, String, serde_json::Value)> = Vec::new();
    for entry in entries {
        let config = serde_json::json!({ "url": entry.url });
        if connectors::validate_config(rss_def, &config).is_err() {
            invalid += 1;
            continue;
        }
        if known_urls.contains(&entry.url) {
            skipped += 1;
            continue;
        }
        if current_instances + created >= MAX_INSTANCES {
            skipped += 1;
            continue;
        }
        let name: String = entry.name.trim().chars().take(80).collect();
        let name = if name.is_empty() {
            entry.url.clone()
        } else {
            name
        };
        let id = connectors::instance_id(rss_def.id, &name, &existing_ids);
        existing_ids.push(id.clone());
        known_urls.insert(entry.url);
        to_create.push((id, rss_def.id.to_string(), name, config));
        created += 1;
    }
    st.db.create_instances(uid, &to_create)?;
    Ok(Json(OpmlImportResult {
        created,
        skipped,
        invalid,
    }))
}

#[utoipa::path(
    get, path = "/api/connectors/export/opml", tag = "connectors",
    responses(
        (status = 200, description = "OPML subscription list", content_type = "text/x-opml", body = String),
        (status = 401, description = "Not logged in", body = ErrorBody),
    )
)]
pub(super) async fn export_opml(
    State(st): State<AppState>,
    ApiUser(uid): ApiUser,
) -> Result<([(axum::http::HeaderName, &'static str); 1], String), ApiError> {
    let defs = connectors::all();
    let rows = connectors::for_user(&st.db, uid)?;
    let entries: Vec<crate::opml::OpmlEntry> = rows
        .iter()
        .filter_map(|uc| {
            let def = connectors::def_for(&defs, uc)?;
            if def.engine != connectors::Engine::Rss {
                return None;
            }
            let url = uc.config.get("url")?.as_str()?.to_string();
            Some(crate::opml::OpmlEntry {
                name: uc.name.clone().unwrap_or_else(|| def.name.to_string()),
                url,
            })
        })
        .collect();
    Ok((
        [(
            axum::http::header::CONTENT_TYPE,
            "text/x-opml; charset=utf-8",
        )],
        crate::opml::render_opml(&entries),
    ))
}

fn validate_discover_url(url: &str) -> Result<String, ApiError> {
    let url = url.trim();
    let parsed = reqwest::Url::parse(url)
        .map_err(|_| ApiError::BadRequest("url must be a valid URL".into()))?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return Err(ApiError::BadRequest("url must be an http(s) URL".into()));
    }
    Ok(url.to_string())
}

#[utoipa::path(
    post, path = "/api/discover", tag = "connectors",
    request_body = DiscoverRequest,
    responses(
        (status = 200, description = "Feed candidates declared by the page (or the URL itself)", body = DiscoverResult),
        (status = 400, description = "Invalid URL", body = ErrorBody),
        (status = 401, description = "Not logged in", body = ErrorBody),
        (status = 429, description = "Fetch capacity busy", body = ErrorBody),
        (status = 502, description = "Upstream fetch failed", body = ErrorBody),
    )
)]
pub(super) async fn discover(
    State(st): State<AppState>,
    ApiUser(_uid): ApiUser,
    body: Result<Json<DiscoverRequest>, JsonRejection>,
) -> Result<Json<DiscoverResult>, ApiError> {
    let Json(body) = body?;
    let url = validate_discover_url(&body.url)?;
    let _permit = st
        .fetch_semaphore
        .try_acquire()
        .map_err(|_| ApiError::TooManyRequests("fetch capacity busy; try again shortly".into()))?;
    let text = crate::net::get_text(&st.client, &url)
        .await
        .map_err(|e| ApiError::BadGateway(e.to_string()))?;
    let candidates = if crate::discover::is_feed_body(&text) {
        vec![FeedCandidate {
            url: url.clone(),
            title: None,
            kind: crate::discover::feed_kind(&text).to_string(),
        }]
    } else {
        crate::discover::parse_feed_links(&text, &url)
            .into_iter()
            .map(|c| FeedCandidate {
                url: c.url,
                title: c.title,
                kind: c.kind.to_string(),
            })
            .collect()
    };
    Ok(Json(DiscoverResult { candidates }))
}

#[utoipa::path(
    post, path = "/api/discover/preview", tag = "connectors",
    request_body = DiscoverRequest,
    responses(
        (status = 200, description = "First items of the feed", body = PreviewResult),
        (status = 400, description = "Invalid URL", body = ErrorBody),
        (status = 401, description = "Not logged in", body = ErrorBody),
        (status = 429, description = "Fetch capacity busy", body = ErrorBody),
        (status = 502, description = "Upstream fetch failed", body = ErrorBody),
    )
)]
pub(super) async fn discover_preview(
    State(st): State<AppState>,
    ApiUser(_uid): ApiUser,
    body: Result<Json<DiscoverRequest>, JsonRejection>,
) -> Result<Json<PreviewResult>, ApiError> {
    let Json(body) = body?;
    let url = validate_discover_url(&body.url)?;
    let _permit = st
        .fetch_semaphore
        .try_acquire()
        .map_err(|_| ApiError::TooManyRequests("fetch capacity busy; try again shortly".into()))?;
    let text = crate::net::get_text(&st.client, &url)
        .await
        .map_err(|e| ApiError::BadGateway(e.to_string()))?;
    let items = crate::parsers::parse_feed_xml(&text, 5)
        .into_iter()
        .map(|i| PreviewItem {
            title: i.title,
            url: (!i.url.is_empty()).then_some(i.url),
        })
        .collect();
    Ok(Json(PreviewResult { items }))
}
