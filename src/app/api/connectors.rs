use axum::extract::{Path, State};
use axum::Json;

use super::dto::{Connector, ConnectorPatch, ErrorBody};
use crate::app::session::ApiUser;
use crate::app::AppState;
use crate::error::ApiError;

#[utoipa::path(
    get, path = "/api/connectors", tag = "connectors",
    responses(
        (status = 200, body = Vec<Connector>),
        (status = 401, description = "Not logged in", body = ErrorBody),
    )
)]
pub(super) async fn list(
    State(_st): State<AppState>,
    ApiUser(_uid): ApiUser,
) -> Result<Json<Vec<Connector>>, ApiError> {
    todo!()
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
    State(_st): State<AppState>,
    ApiUser(_uid): ApiUser,
    Path(_id): Path<String>,
    Json(_patch): Json<ConnectorPatch>,
) -> Result<Json<Connector>, ApiError> {
    todo!()
}
