mod auth;
mod connectors;
pub(crate) mod dto;
mod feed;

use utoipa::OpenApi;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::AppState;

#[derive(OpenApi)]
#[openapi(
    info(title = "feed-aggregator", description = "Personal feed aggregator API"),
    tags(
        (name = "auth", description = "Accounts and cookie sessions"),
        (name = "connectors", description = "Per-user connector settings"),
        (name = "feed", description = "Aggregated items and fetching"),
    )
)]
struct ApiDoc;

/// Every documented `/api` route. Authentication is the `session` cookie.
pub(super) fn router() -> OpenApiRouter<AppState> {
    let mut doc = ApiDoc::openapi();
    // The crate has no license; utoipa would emit an empty one.
    doc.info.license = None;
    OpenApiRouter::with_openapi(doc)
        .routes(routes!(auth::register))
        .routes(routes!(auth::login))
        .routes(routes!(auth::logout))
        .routes(routes!(auth::me))
        .routes(routes!(connectors::list))
        .routes(routes!(connectors::update))
        .routes(routes!(feed::feed))
        .routes(routes!(feed::fetch))
}
