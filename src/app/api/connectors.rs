use std::collections::HashMap;

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::Json;

use super::dto::{Connector, ConnectorConfigField, ConnectorPatch, ErrorBody};
use crate::app::session::ApiUser;
use crate::app::AppState;
use crate::connectors::{self, ConnectorDef};
use crate::db::{DbResult, UserConnector};
use crate::error::ApiError;

/// The user's connectors in registry order; rows whose connector left the registry are skipped.
fn user_connectors(st: &AppState, uid: i64) -> DbResult<Vec<Connector>> {
    let mut rows: HashMap<String, UserConnector> = connectors::for_user(&st.db, uid)?
        .into_iter()
        .map(|uc| (uc.connector_id.clone(), uc))
        .collect();
    Ok(connectors::all()
        .iter()
        .filter_map(|def| Some(connector(def, rows.remove(def.id)?)))
        .collect())
}

fn connector(def: &ConnectorDef, uc: UserConnector) -> Connector {
    Connector {
        connector_id: uc.connector_id,
        name: def.name.to_string(),
        category: def.category.to_string(),
        engine: def.engine.as_str().to_string(),
        description: def.description.to_string(),
        enabled: uc.enabled,
        config: uc.config,
        config_fields: def
            .config_fields
            .iter()
            .map(ConnectorConfigField::from)
            .collect(),
    }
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
    patch, path = "/api/connectors/{id}", tag = "connectors",
    params(("id" = String, Path, description = "Connector id")),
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
    let Some(def) = defs.iter().find(|d| d.id == id) else {
        return Err(ApiError::NotFound);
    };
    let Json(patch) = patch?;
    if let Some(config) = &patch.config {
        connectors::validate_config(def, config).map_err(ApiError::BadRequest)?;
    }
    connectors::seed_for_user(&st.db, uid)?;
    if let Some(enabled) = patch.enabled {
        st.db.set_enabled(uid, &id, enabled)?;
    }
    if let Some(config) = patch.config {
        st.db.set_config(uid, &id, config)?;
    }
    user_connectors(&st, uid)?
        .into_iter()
        .find(|c| c.connector_id == id)
        .map(Json)
        .ok_or(ApiError::NotFound)
}
