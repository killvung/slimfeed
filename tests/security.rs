use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::Arc;

use serde_json::{json, Value};
use slimfeed::app::{router, AppState};
use slimfeed::net::{is_public_ip, public_only};

const FEED: &str = r#"<rss><channel><item><title>Internal secret</title><link>https://internal.example/1</link></item></channel></rss>"#;

static N: AtomicU32 = AtomicU32::new(0);

async fn spawn(allow_private: bool) -> String {
    let n = N.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!("fa-sec-{}-{n}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let path = path.to_string_lossy();
    let mut state = if allow_private {
        AppState::new_allow_private(&path)
    } else {
        AppState::new(&path)
    }
    .unwrap();
    state.allow_registration = true;
    state.fetch_cooldown_secs = 0;
    let app = router(state);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}")
}

async fn serve(app: axum::Router) -> SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    addr
}

async fn counting_feed() -> (SocketAddr, Arc<AtomicUsize>) {
    let hits = Arc::new(AtomicUsize::new(0));
    let h = hits.clone();
    let app = axum::Router::new().fallback(move || {
        let h = h.clone();
        async move {
            h.fetch_add(1, Ordering::SeqCst);
            FEED
        }
    });
    (serve(app).await, hits)
}

async fn redirector(target: String) -> SocketAddr {
    let app = axum::Router::new()
        .fallback(move || async move { axum::response::Redirect::temporary(&target) });
    serve(app).await
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap()
}

async fn register(c: &reqwest::Client, base: &str, name: &str) -> String {
    let r = c
        .post(format!("{base}/api/auth/register"))
        .json(&json!({ "username": name, "password": "secret123456" }))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 201, "register {name}");
    r.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string()
}

async fn patch(c: &reqwest::Client, base: &str, session: &str, id: &str, body: Value) {
    let r = c
        .patch(format!("{base}/api/connectors/{id}"))
        .header("cookie", session)
        .json(&body)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200, "PATCH {id} {body}");
}

/// Registers `name` with only `custom_rss` enabled, pointed at `url`; returns the
/// session cookie.
async fn user_with_custom_rss(c: &reqwest::Client, base: &str, name: &str, url: &str) -> String {
    let session = register(c, base, name).await;
    for id in ["lemmy", "hackernews", "rss_bbc"] {
        patch(c, base, &session, id, json!({ "enabled": false })).await;
    }
    patch(
        c,
        base,
        &session,
        "custom_rss",
        json!({ "config": { "url": url } }),
    )
    .await;
    patch(c, base, &session, "custom_rss", json!({ "enabled": true })).await;
    session
}

/// Runs a fetch and returns (fetch summary, feed JSON).
async fn fetch(c: &reqwest::Client, base: &str, session: &str) -> (String, Value) {
    let r = c
        .post(format!("{base}/api/fetch"))
        .header("cookie", session)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200, "POST /api/fetch");
    let result: Value = r.json().await.unwrap();
    let summary = result["summary"].as_str().unwrap().to_string();
    let feed = c
        .get(format!("{base}/api/feed"))
        .header("cookie", session)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    (summary, feed)
}

async fn mastodon_enabled(c: &reqwest::Client, base: &str, session: &str) -> bool {
    let v: Value = c
        .get(format!("{base}/api/connectors"))
        .header("cookie", session)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    v.as_array()
        .unwrap()
        .iter()
        .find(|x| x["connector_id"] == "mastodon")
        .unwrap()["enabled"]
        .as_bool()
        .unwrap()
}

async fn assert_forbidden(r: reqwest::Response) {
    assert_eq!(r.status(), 403);
    let body: Value = r.json().await.unwrap();
    assert_eq!(body, json!({ "error": "forbidden" }));
}

#[tokio::test]
async fn cross_site_origin_is_rejected() {
    let base = spawn(true).await;
    let c = client();
    let s = register(&c, &base, "victim").await;

    let r = c
        .patch(format!("{base}/api/connectors/mastodon"))
        .header("cookie", &s)
        .header("origin", "https://evil.example")
        .json(&json!({ "enabled": true }))
        .send()
        .await
        .unwrap();
    assert_forbidden(r).await;
    assert!(
        !mastodon_enabled(&c, &base, &s).await,
        "cross-site PATCH applied"
    );

    let r = c
        .post(format!("{base}/api/auth/register"))
        .header("origin", "https://evil.example")
        .json(&json!({ "username": "csrf", "password": "secret123456" }))
        .send()
        .await
        .unwrap();
    assert!(r.headers().get("set-cookie").is_none());
    assert_forbidden(r).await;

    // a port mismatch is another origin
    let port: u16 = base.rsplit(':').next().unwrap().parse().unwrap();
    let other_port = port.wrapping_add(1);
    let r = c
        .post(format!("{base}/api/auth/logout"))
        .header("cookie", &s)
        .header("origin", format!("http://127.0.0.1:{other_port}"))
        .send()
        .await
        .unwrap();
    assert_forbidden(r).await;

    // safe methods are not guarded
    let r = c
        .get(format!("{base}/api/me"))
        .header("cookie", &s)
        .header("origin", "https://evil.example")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
}

#[tokio::test]
async fn sec_fetch_site_cross_site_is_rejected() {
    let base = spawn(true).await;
    let c = client();
    let s = register(&c, &base, "victim").await;
    let r = c
        .post(format!("{base}/api/auth/logout"))
        .header("cookie", &s)
        .header("sec-fetch-site", "cross-site")
        .send()
        .await
        .unwrap();
    assert_forbidden(r).await;
    let r = c
        .get(format!("{base}/api/me"))
        .header("cookie", &s)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200, "cross-site logout ended the session");
}

#[tokio::test]
async fn same_origin_requests_are_allowed() {
    let base = spawn(true).await;
    let c = client();
    let r = c
        .post(format!("{base}/api/auth/register"))
        .header("origin", &base)
        .header("sec-fetch-site", "same-origin")
        .json(&json!({ "username": "local", "password": "secret123456" }))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 201);
    let s = r.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    let r = c
        .patch(format!("{base}/api/connectors/mastodon"))
        .header("cookie", &s)
        .header("origin", &base)
        .json(&json!({ "enabled": true }))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert!(mastodon_enabled(&c, &base, &s).await);
}

#[tokio::test]
async fn protected_app_does_not_fetch_loopback_urls() {
    let base = spawn(false).await;
    let c = client();
    let (addr, hits) = counting_feed().await;
    let port = addr.port();
    for (i, url) in [
        format!("http://127.0.0.1:{port}/feed.xml"),
        format!("http://localhost:{port}/feed.xml"),
        format!("http://0.0.0.0:{port}/feed.xml"),
        format!("http://[::ffff:127.0.0.1]:{port}/feed.xml"),
        format!("http://2130706433:{port}/feed.xml"),
    ]
    .iter()
    .enumerate()
    {
        let s = user_with_custom_rss(&c, &base, &format!("mallory{i}"), url).await;
        let (summary, feed) = fetch(&c, &base, &s).await;
        assert!(
            summary.contains("custom_rss:ERROR") && summary.contains("public"),
            "{url}: summary {summary}"
        );
        assert_eq!(feed, json!([]), "{url}");
    }
    assert_eq!(hits.load(Ordering::SeqCst), 0, "local server was contacted");
}

#[tokio::test]
async fn allow_private_app_fetches_loopback_urls() {
    let base = spawn(true).await;
    let c = client();
    let (addr, hits) = counting_feed().await;
    let url = format!("http://{addr}/feed.xml");
    let s = user_with_custom_rss(&c, &base, "trusted", &url).await;
    let (summary, feed) = fetch(&c, &base, &s).await;
    assert!(summary.contains("custom_rss:1"), "summary {summary}");
    assert!(feed.to_string().contains("Internal secret"));
    assert_eq!(hits.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn public_only_client_blocks_redirects_to_private_hosts() {
    let (feed_addr, hits) = counting_feed().await;
    let port = feed_addr.port();
    let to_ip = redirector(format!("http://127.0.0.1:{port}/feed.xml")).await;
    let to_name = redirector(format!("http://localhost:{port}/feed.xml")).await;
    let to_file = redirector("file:///etc/passwd".into()).await;
    // DNS overrides bypass the custom resolver, standing in for public hosts.
    let c = public_only(reqwest::Client::builder())
        .resolve("feed.test", feed_addr)
        .resolve("to-ip.test", to_ip)
        .resolve("to-name.test", to_name)
        .resolve("to-file.test", to_file)
        .build()
        .unwrap();

    let ok = c
        .get(format!("http://feed.test:{port}/feed.xml"))
        .send()
        .await
        .unwrap();
    assert_eq!(ok.status(), 200);
    assert_eq!(hits.load(Ordering::SeqCst), 1);

    for (host, addr) in [
        ("to-ip.test", to_ip),
        ("to-name.test", to_name),
        ("to-file.test", to_file),
    ] {
        let r = c
            .get(format!("http://{host}:{}/", addr.port()))
            .send()
            .await;
        let followed = r.as_ref().is_ok_and(|r| !r.status().is_redirection());
        assert!(!followed, "{host}: redirect followed: {r:?}");
    }
    assert_eq!(
        hits.load(Ordering::SeqCst),
        1,
        "redirect reached local server"
    );
}

#[test]
fn ip_classification() {
    for ip in [
        "0.0.0.0",
        "0.1.2.3",
        "10.0.0.1",
        "100.64.0.1",
        "100.127.255.255",
        "127.0.0.1",
        "127.255.255.254",
        "169.254.169.254",
        "172.16.0.1",
        "172.31.255.255",
        "192.0.0.1",
        "192.0.2.1",
        "192.168.1.1",
        "198.18.0.1",
        "224.0.0.1",
        "240.0.0.1",
        "255.255.255.255",
        "::",
        "::1",
        "::127.0.0.1",
        "::ffff:127.0.0.1",
        "::ffff:10.0.0.1",
        "::ffff:169.254.169.254",
        "64:ff9b::a9fe:a9fe",
        "fc00::1",
        "fd12:3456::1",
        "fe80::1",
        "fec0::1",
        "ff02::1",
        "2001:db8::1",
    ] {
        assert!(
            !is_public_ip(ip.parse::<IpAddr>().unwrap()),
            "{ip} should be blocked"
        );
    }
    for ip in [
        "1.1.1.1",
        "8.8.8.8",
        "93.184.216.34",
        "100.63.255.255",
        "100.128.0.1",
        "172.15.255.255",
        "172.32.0.1",
        "192.169.0.1",
        "223.255.255.254",
        "::ffff:8.8.8.8",
        "64:ff9b::808:808",
        "2606:4700:4700::1111",
        "2a00:1450:4001:80b::200e",
    ] {
        assert!(
            is_public_ip(ip.parse::<IpAddr>().unwrap()),
            "{ip} should be allowed"
        );
    }
}

#[tokio::test]
async fn responses_carry_security_headers() {
    let base = spawn(false).await;
    let r = client()
        .get(format!("{base}/healthz"))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let h = r.headers();
    assert_eq!(h["x-content-type-options"], "nosniff");
    assert_eq!(h["x-frame-options"], "DENY");
    assert_eq!(h["referrer-policy"], "same-origin");
    let csp = h["content-security-policy"].to_str().unwrap();
    assert!(csp.contains("default-src 'self'"), "{csp}");
    assert!(csp.contains("frame-ancestors 'none'"), "{csp}");
}

#[tokio::test]
async fn oversized_upstream_body_is_rejected() {
    // 3MB of RSS-shaped padding, over the 2MB cap.
    let big = format!(
        "<rss><channel><item><title>{}</title></item></channel></rss>",
        "x".repeat(3 * 1024 * 1024)
    );
    let app = axum::Router::new().fallback(move || {
        let big = big.clone();
        async move { big }
    });
    let addr = serve(app).await;

    let base = spawn(true).await;
    let c = client();
    let s = user_with_custom_rss(&c, &base, "mallory", &format!("http://{addr}/feed.xml")).await;
    let r = c
        .post(format!("{base}/api/fetch"))
        .header("cookie", &s)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let v: Value = r.json().await.unwrap();
    let rss = v["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["connector_id"] == "custom_rss")
        .unwrap();
    assert!(rss["inserted"].is_null(), "{rss}");
    assert!(
        rss["error"].as_str().unwrap().contains("larger than"),
        "{rss}"
    );
}
