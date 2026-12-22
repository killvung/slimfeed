use std::borrow::Cow;

use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use axum::http::{StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::Json;
use rust_embed::RustEmbed;

use super::api::dto::ErrorBody;

/// `allow_missing` keeps the crate building before `frontend/build` exists; [`spa`] then 404s.
#[derive(RustEmbed)]
#[folder = "frontend/build"]
#[allow_missing = true]
struct Assets;

/// Serves the embedded SvelteKit build for any path no route matched.
pub async fn spa(uri: Uri) -> Response {
    let path = uri.path();
    serve(path.strip_prefix('/').unwrap_or(path), |p| {
        Assets::get(p).map(|f| Asset {
            mime: f.metadata.mimetype().to_owned(),
            bytes: f.data,
        })
    })
}

struct Asset {
    bytes: Cow<'static, [u8]>,
    mime: String,
}

const INDEX: &str = "index.html";

/// `path` is relative to the build root, without a leading `/`.
fn serve(path: &str, lookup: impl Fn(&str) -> Option<Asset>) -> Response {
    if path == "api" || path.starts_with("api/") {
        let body = ErrorBody {
            error: "not found".into(),
        };
        return (StatusCode::NOT_FOUND, Json(body)).into_response();
    }
    let path = if path.is_empty() { INDEX } else { path };
    if let Some(asset) = lookup(path) {
        let cache = if path.starts_with("_app/immutable/") {
            "public, max-age=31536000, immutable"
        } else {
            "no-cache"
        };
        return asset_response(asset, cache);
    }
    match lookup(INDEX) {
        Some(index) => asset_response(index, "no-cache"),
        None => (StatusCode::NOT_FOUND, "frontend not built").into_response(),
    }
}

fn asset_response(asset: Asset, cache: &'static str) -> Response {
    (
        [
            (CONTENT_TYPE, asset.mime),
            (CACHE_CONTROL, cache.to_owned()),
        ],
        asset.bytes,
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use axum::body::to_bytes;

    use super::*;

    const INDEX_HTML: &[u8] = b"<!doctype html><title>app</title>";
    const IMMUTABLE: &str = "public, max-age=31536000, immutable";

    fn files() -> HashMap<&'static str, (&'static [u8], &'static str)> {
        HashMap::from([
            ("index.html", (INDEX_HTML, "text/html")),
            (
                "_app/immutable/x.js",
                (&b"console.log(1)"[..], "text/javascript"),
            ),
            ("favicon.png", (&b"\x89PNG"[..], "image/png")),
        ])
    }

    fn lookup_in(
        files: HashMap<&'static str, (&'static [u8], &'static str)>,
    ) -> impl Fn(&str) -> Option<Asset> {
        move |path| {
            files.get(path).map(|(bytes, mime)| Asset {
                bytes: Cow::Borrowed(*bytes),
                mime: (*mime).to_owned(),
            })
        }
    }

    async fn get(path: &str) -> (StatusCode, Option<String>, Option<String>, Vec<u8>) {
        parts(serve(path, lookup_in(files()))).await
    }

    async fn parts(res: Response) -> (StatusCode, Option<String>, Option<String>, Vec<u8>) {
        let header = |name| {
            res.headers()
                .get(name)
                .map(|v: &axum::http::HeaderValue| v.to_str().unwrap().to_owned())
        };
        let (ct, cc) = (header(CONTENT_TYPE), header(CACHE_CONTROL));
        let status = res.status();
        let body = to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec();
        (status, ct, cc, body)
    }

    #[tokio::test]
    async fn unknown_api_path_is_json_404() {
        for path in ["api/x", "api", "api/feed/nope"] {
            let (status, ct, _, body) = get(path).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
            assert_eq!(ct.as_deref(), Some("application/json"), "{path}");
            let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
            assert_eq!(json, serde_json::json!({"error": "not found"}), "{path}");
        }
    }

    #[tokio::test]
    async fn api_prefix_requires_segment_boundary() {
        let (status, _, _, body) = get("apidocs").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, INDEX_HTML);
    }

    #[tokio::test]
    async fn immutable_asset_is_cached_forever() {
        let (status, ct, cc, body) = get("_app/immutable/x.js").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(ct.as_deref(), Some("text/javascript"));
        assert_eq!(cc.as_deref(), Some(IMMUTABLE));
        assert_eq!(body, b"console.log(1)");
    }

    #[tokio::test]
    async fn other_asset_is_no_cache() {
        let (status, ct, cc, body) = get("favicon.png").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(ct.as_deref(), Some("image/png"));
        assert_eq!(cc.as_deref(), Some("no-cache"));
        assert_eq!(body, b"\x89PNG");
    }

    #[tokio::test]
    async fn client_routes_and_root_get_index() {
        for path in [
            "dashboard",
            "login",
            "",
            "index.html",
            "_app/immutable/missing.js",
        ] {
            let (status, ct, cc, body) = get(path).await;
            assert_eq!(status, StatusCode::OK, "{path:?}");
            assert_eq!(ct.as_deref(), Some("text/html"), "{path:?}");
            assert_eq!(cc.as_deref(), Some("no-cache"), "{path:?}");
            assert_eq!(body, INDEX_HTML, "{path:?}");
        }
    }

    #[tokio::test]
    async fn missing_index_is_plain_404() {
        let mut files = files();
        files.remove("index.html");
        for path in ["", "dashboard"] {
            let (status, ct, _, body) = parts(serve(path, lookup_in(files.clone()))).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{path:?}");
            assert!(ct.unwrap().starts_with("text/plain"), "{path:?}");
            assert_eq!(body, b"frontend not built", "{path:?}");
        }
    }

    #[tokio::test]
    async fn spa_handler_without_build_does_not_panic() {
        let res = spa(Uri::from_static("/dashboard")).await;
        assert!(matches!(
            res.status(),
            StatusCode::OK | StatusCode::NOT_FOUND
        ));
        let res = spa(Uri::from_static("/api/nope")).await;
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
        let (_, ct, _, _) = parts(res).await;
        assert_eq!(ct.as_deref(), Some("application/json"));
    }
}
