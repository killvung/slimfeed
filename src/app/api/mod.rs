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
    info(
        title = "slimfeed",
        description = "Personal slimfeed API",
        license(name = "MIT")
    ),
    tags(
        (name = "auth", description = "Accounts and cookie sessions"),
        (name = "connectors", description = "Per-user connector settings"),
        (name = "feed", description = "Aggregated items and fetching"),
    )
)]
struct ApiDoc;

/// Every documented `/api` route. Authentication is the `session` cookie.
pub(super) fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::with_openapi(ApiDoc::openapi())
        .routes(routes!(auth::register))
        .routes(routes!(auth::login))
        .routes(routes!(auth::logout))
        .routes(routes!(auth::me))
        .routes(routes!(connectors::list, connectors::create))
        .routes(routes!(connectors::update, connectors::delete))
        .routes(routes!(connectors::import_opml))
        .routes(routes!(connectors::export_opml))
        .routes(routes!(connectors::discover))
        .routes(routes!(connectors::discover_preview))
        .routes(routes!(feed::feed))
        .routes(routes!(feed::update_item))
        .routes(routes!(feed::list_rules, feed::create_rule))
        .routes(routes!(feed::delete_rule))
        .routes(routes!(feed::digest))
        .routes(routes!(feed::rotate_token))
        .routes(routes!(feed::feed_xml))
        .routes(routes!(feed::public_feed))
        .routes(routes!(feed::clusters))
        .routes(routes!(feed::fetch))
}
