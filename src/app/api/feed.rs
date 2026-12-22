use axum::extract::{Query, State};
use axum::Json;

use super::dto::{ErrorBody, FeedItem, FeedQuery, FetchResult};
use crate::app::session::ApiUser;
use crate::app::AppState;
use crate::error::ApiError;
use crate::fetcher;

const DEFAULT_LIMIT: usize = 50;
const MAX_LIMIT: usize = 500;

#[utoipa::path(
    get, path = "/api/feed", tag = "feed",
    params(FeedQuery),
    responses(
        (status = 200, description = "Newest first, from enabled connectors only", body = Vec<FeedItem>),
        (status = 401, description = "Not logged in", body = ErrorBody),
    )
)]
pub(super) async fn feed(
    State(st): State<AppState>,
    ApiUser(uid): ApiUser,
    Query(q): Query<FeedQuery>,
) -> Result<Json<Vec<FeedItem>>, ApiError> {
    let limit = q.limit.unwrap_or(DEFAULT_LIMIT).min(MAX_LIMIT);
    let items = st.db.feed_for_user(uid, limit)?;
    Ok(Json(items.into_iter().map(FeedItem::from).collect()))
}

#[utoipa::path(
    post, path = "/api/fetch", tag = "feed",
    responses(
        (status = 200, description = "Fetches every enabled connector now", body = FetchResult),
        (status = 401, description = "Not logged in", body = ErrorBody),
    )
)]
pub(super) async fn fetch(
    State(st): State<AppState>,
    ApiUser(uid): ApiUser,
) -> Result<Json<FetchResult>, ApiError> {
    let report = fetcher::fetch_all(&st.db, &st.client, uid).await?;
    Ok(Json(report.into()))
}
