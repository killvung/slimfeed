use axum::extract::{Query, State};
use axum::Json;

use super::dto::{ErrorBody, FeedItem, FeedQuery, FetchResult};
use crate::app::session::ApiUser;
use crate::app::AppState;
use crate::error::ApiError;

#[utoipa::path(
    get, path = "/api/feed", tag = "feed",
    params(FeedQuery),
    responses(
        (status = 200, description = "Newest first, from enabled connectors only", body = Vec<FeedItem>),
        (status = 401, description = "Not logged in", body = ErrorBody),
    )
)]
pub(super) async fn feed(
    State(_st): State<AppState>,
    ApiUser(_uid): ApiUser,
    Query(_q): Query<FeedQuery>,
) -> Result<Json<Vec<FeedItem>>, ApiError> {
    todo!()
}

#[utoipa::path(
    post, path = "/api/fetch", tag = "feed",
    responses(
        (status = 200, description = "Fetches every enabled connector now", body = FetchResult),
        (status = 401, description = "Not logged in", body = ErrorBody),
    )
)]
pub(super) async fn fetch(
    State(_st): State<AppState>,
    ApiUser(_uid): ApiUser,
) -> Result<Json<FetchResult>, ApiError> {
    todo!()
}
