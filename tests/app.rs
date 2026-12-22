use std::sync::atomic::{AtomicU32, Ordering};

use feed_aggregator::app::{router, AppState};

static N: AtomicU32 = AtomicU32::new(0);

async fn spawn() -> String {
    let n = N.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!("fa-test-{}-{n}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let state = AppState::new(&path.to_string_lossy()).unwrap();
    let app = router(state);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}")
}

async fn serve_feed(xml: &'static str) -> String {
    let app =
        axum::Router::new().route("/feed.xml", axum::routing::get(move || async move { xml }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}/feed.xml")
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap()
}

/// Registers `name`, disables every connector, then enables only `connector`
/// pointed at `url`. Returns the session cookie.
async fn user_with_only(
    c: &reqwest::Client,
    base: &str,
    name: &str,
    connector: &str,
    url: &str,
) -> String {
    let r = c
        .post(format!("{base}/register"))
        .form(&[("username", name), ("password", "secret123")])
        .send()
        .await
        .unwrap();
    let session = r.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    let v: serde_json::Value = c
        .get(format!("{base}/api/connectors"))
        .header("cookie", &session)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    for conn in v.as_array().unwrap() {
        let id = conn["connector_id"].as_str().unwrap();
        c.post(format!("{base}/connectors/{id}/toggle"))
            .header("cookie", &session)
            .form(&[("x", "")])
            .send()
            .await
            .unwrap();
    }
    let cfg = serde_json::json!({ "url": url }).to_string();
    c.post(format!("{base}/connectors/{connector}/config"))
        .header("cookie", &session)
        .form(&[("config", cfg.as_str())])
        .send()
        .await
        .unwrap();
    c.post(format!("{base}/connectors/{connector}/toggle"))
        .header("cookie", &session)
        .form(&[("enabled", "on")])
        .send()
        .await
        .unwrap();
    session
}

#[tokio::test]
#[ignore = "known bug: items are shared per source_id, so per-user feeds leak across users"]
async fn custom_feed_items_are_not_visible_to_other_users() {
    let base = spawn().await;
    let c = client();
    let feed = serve_feed(
        r#"<rss><channel><item><title>Alice private</title><link>https://alice.example/1</link></item></channel></rss>"#,
    )
    .await;
    let alice = user_with_only(&c, &base, "alice", "custom_rss", &feed).await;
    c.post(format!("{base}/fetch"))
        .header("cookie", &alice)
        .send()
        .await
        .unwrap();

    let bob = user_with_only(&c, &base, "bob", "custom_rss", "http://127.0.0.1:1/bob.xml").await;
    let feed: serde_json::Value = c
        .get(format!("{base}/api/feed"))
        .header("cookie", &bob)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(
        !feed.to_string().contains("alice.example"),
        "bob sees alice's items: {feed}"
    );
}

#[tokio::test]
#[ignore = "known bug: feed item URLs are rendered as links without a scheme check"]
async fn dashboard_does_not_render_javascript_links() {
    let base = spawn().await;
    let c = client();
    let feed = serve_feed(
        r#"<rss><channel><item><title>Click me</title><link>javascript:alert(document.cookie)</link></item></channel></rss>"#,
    )
    .await;
    let s = user_with_only(&c, &base, "eve", "custom_rss", &feed).await;
    c.post(format!("{base}/fetch"))
        .header("cookie", &s)
        .send()
        .await
        .unwrap();
    let body = c
        .get(format!("{base}/dashboard"))
        .header("cookie", &s)
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(body.contains("Click me"), "item not rendered");
    assert!(
        !body.contains(r#"href="javascript:"#),
        "javascript: link rendered"
    );
}

#[tokio::test]
#[ignore = "known bug: fetch summary is not URL-encoded, so '&' truncates the message"]
async fn fetch_summary_survives_redirect() {
    let base = spawn().await;
    let c = client();
    let s = user_with_only(
        &c,
        &base,
        "carol",
        "custom_rss",
        "http://127.0.0.1:1/x?a=1&b=2",
    )
    .await;
    let r = c
        .post(format!("{base}/fetch"))
        .header("cookie", &s)
        .send()
        .await
        .unwrap();
    let loc = r.headers()["location"].to_str().unwrap().to_string();
    let body = c
        .get(format!("{base}{loc}"))
        .header("cookie", &s)
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    let msg = body
        .split("<p><b>")
        .nth(1)
        .and_then(|m| m.split("</b></p>").next())
        .unwrap_or_default();
    assert!(
        msg.contains("b=2"),
        "message truncated to {msg:?}; location was {loc}"
    );
}

#[tokio::test]
async fn health_and_auth_flow_and_isolation() {
    let base = spawn().await;
    let c = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();

    let r = c.get(format!("{base}/healthz")).send().await.unwrap();
    assert_eq!(r.status(), 200);
    assert!(r.text().await.unwrap().contains("ok"));

    // unauth redirects to login
    let r = c.get(format!("{base}/dashboard")).send().await.unwrap();
    assert!(r.status().is_redirection());

    // register alice
    let r = c
        .post(format!("{base}/register"))
        .form(&[("username", "alice"), ("password", "secret123")])
        .send()
        .await
        .unwrap();
    assert!(r.status().is_redirection(), "status {}", r.status());
    let cookie = r
        .headers()
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    assert!(cookie.contains("session="));

    // bad login rejected (no cookie)
    let r = c
        .post(format!("{base}/login"))
        .form(&[("username", "alice"), ("password", "wrong")])
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 401);

    // correct login works, dashboard lists connectors
    let r = c
        .post(format!("{base}/login"))
        .form(&[("username", "alice"), ("password", "secret123")])
        .send()
        .await
        .unwrap();
    assert!(r.status().is_redirection());
    let cookie2 = r
        .headers()
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let session = cookie2.split(';').next().unwrap().to_string();

    let r = c
        .get(format!("{base}/dashboard"))
        .header("cookie", &session)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let body = r.text().await.unwrap();
    assert!(
        body.contains("Lemmy"),
        "dashboard missing connectors: {body:.200}"
    );

    // toggle a connector on, change its config; visible via API
    let r = c
        .post(format!("{base}/connectors/mastodon/toggle"))
        .header("cookie", &session)
        .form(&[("enabled", "on")])
        .send()
        .await
        .unwrap();
    assert!(r.status().is_redirection());
    let r = c
        .post(format!("{base}/connectors/custom_rss/config"))
        .header("cookie", &session)
        .form(&[("config", r#"{"url":"https://example.com/feed.xml"}"#)])
        .send()
        .await
        .unwrap();
    assert!(r.status().is_redirection());

    let r = c
        .get(format!("{base}/api/connectors"))
        .header("cookie", &session)
        .send()
        .await
        .unwrap();
    let v: serde_json::Value = r.json().await.unwrap();
    let arr = v.as_array().unwrap();
    let mast = arr
        .iter()
        .find(|x| x["connector_id"] == "mastodon")
        .unwrap();
    assert_eq!(mast["enabled"], true);
    let rss = arr
        .iter()
        .find(|x| x["connector_id"] == "custom_rss")
        .unwrap();
    assert!(rss["config"].to_string().contains("example.com"));

    // second user isolated: mastodon disabled by default for bob
    let r = c
        .post(format!("{base}/register"))
        .form(&[("username", "bob"), ("password", "secret123")])
        .send()
        .await
        .unwrap();
    let bcookie = r
        .headers()
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let bsession = bcookie.split(';').next().unwrap().to_string();
    let r = c
        .get(format!("{base}/api/connectors"))
        .header("cookie", &bsession)
        .send()
        .await
        .unwrap();
    let v: serde_json::Value = r.json().await.unwrap();
    let mast = v
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["connector_id"] == "mastodon")
        .unwrap();
    assert_eq!(
        mast["enabled"], false,
        "bob must not inherit alice's toggle"
    );

    // duplicate registration rejected
    let r = c
        .post(format!("{base}/register"))
        .form(&[("username", "alice"), ("password", "secret123")])
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 409);
}
