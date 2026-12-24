use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;

use super::dto::{Connector, ConnectorConfigField, ConnectorCreate, ConnectorPatch, ErrorBody};
use crate::app::session::ApiUser;
use crate::app::AppState;
use crate::connectors::{self, ConnectorDef};
use crate::db::{DbResult, UserConnector};
use crate::error::ApiError;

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
    let existing: Vec<String> = connectors::for_user(&st.db, uid)?
        .into_iter()
        .map(|uc| uc.connector_id)
        .collect();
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
