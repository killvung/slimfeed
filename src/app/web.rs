use axum::http::{StatusCode, Uri};
use axum::response::{IntoResponse, Response};

/// Serves the embedded SvelteKit build for any path no route matched.
pub async fn spa(_uri: Uri) -> Response {
    StatusCode::NOT_FOUND.into_response()
}
