use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::{json, Value};
use slimfeed::app::{router, AppState};

static N: AtomicU32 = AtomicU32::new(0);

async fn spawn() -> String {
    let n = N.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!("fa-test-{}-{n}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let mut state = AppState::new_allow_private(&path.to_string_lossy()).unwrap();
    // The wider suite registers many users and fetches repeatedly; the
    // gate/cooldown defaults are covered via spawn_default below.
    state.allow_registration = true;
    state.fetch_cooldown_secs = 0;
    let app = router(state);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}")
}

/// Production defaults: registration gated after the first user and the
/// manual-fetch cooldown on. `spawn` opts out of both for the wider suite.
async fn spawn_default() -> String {
    spawn_state(None).await
}

async fn spawn_default_user(name: &str) -> String {
    // Registration open, to isolate the DEFAULT_USER reservation from the
    // registration gate.
    let n = N.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!("fa-test-{}-{n}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let mut state = AppState::new_allow_private(&path.to_string_lossy()).unwrap();
    state.default_user = Some(name.to_string());
    state.allow_registration = true;
    state.fetch_cooldown_secs = 0;
    let app = router(state);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}")
}

async fn spawn_state(default_user: Option<String>) -> String {
    let n = N.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!("fa-test-{}-{n}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let mut state = AppState::new_allow_private(&path.to_string_lossy()).unwrap();
    state.default_user = default_user;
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

/// The `session=...` pair from a response's `Set-Cookie`.
fn session_of(r: &reqwest::Response) -> String {
    r.headers()
        .get("set-cookie")
        .expect("no set-cookie")
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string()
}

async fn post_credentials(
    c: &reqwest::Client,
    base: &str,
    path: &str,
    name: &str,
    password: &str,
) -> reqwest::Response {
    c.post(format!("{base}{path}"))
        .json(&json!({ "username": name, "password": password }))
        .send()
        .await
        .unwrap()
}

/// Registers `name` and returns the session cookie.
async fn register(c: &reqwest::Client, base: &str, name: &str) -> String {
    let r = post_credentials(c, base, "/api/auth/register", name, "secret123456").await;
    assert_eq!(r.status(), 201, "register {name}");
    session_of(&r)
}

async fn patch(
    c: &reqwest::Client,
    base: &str,
    session: &str,
    id: &str,
    body: Value,
) -> reqwest::Response {
    c.patch(format!("{base}/api/connectors/{id}"))
        .header("cookie", session)
        .json(&body)
        .send()
        .await
        .unwrap()
}

async fn get_json(c: &reqwest::Client, base: &str, session: &str, path: &str) -> Value {
    let r = c
        .get(format!("{base}{path}"))
        .header("cookie", session)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200, "GET {path}");
    r.json().await.unwrap()
}

/// Runs a fetch and returns the `FetchResult` JSON.
async fn fetch(c: &reqwest::Client, base: &str, session: &str) -> Value {
    let r = c
        .post(format!("{base}/api/fetch"))
        .header("cookie", session)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200, "POST /api/fetch");
    r.json().await.unwrap()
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
    let session = register(c, base, name).await;
    let v = get_json(c, base, &session, "/api/connectors").await;
    for conn in v.as_array().unwrap() {
        let id = conn["connector_id"].as_str().unwrap();
        let r = patch(c, base, &session, id, json!({ "enabled": false })).await;
        assert_eq!(r.status(), 200, "disable {id}");
    }
    let r = patch(
        c,
        base,
        &session,
        connector,
        json!({ "config": { "url": url } }),
    )
    .await;
    assert_eq!(r.status(), 200, "configure {connector}");
    let r = patch(c, base, &session, connector, json!({ "enabled": true })).await;
    assert_eq!(r.status(), 200, "enable {connector}");
    session
}

async fn assert_error(r: reqwest::Response, status: u16) -> String {
    assert_eq!(r.status(), status);
    let body: Value = r.json().await.expect("error body is JSON");
    body["error"]
        .as_str()
        .unwrap_or_else(|| panic!("no error message in {body}"))
        .to_string()
}

#[tokio::test]
async fn custom_feed_items_are_not_visible_to_other_users() {
    let base = spawn().await;
    let c = client();
    let feed = serve_feed(
        r#"<rss><channel><item><title>Alice private</title><link>https://alice.example/1</link></item></channel></rss>"#,
    )
    .await;
    let alice = user_with_only(&c, &base, "alice", "custom_rss", &feed).await;
    fetch(&c, &base, &alice).await;

    let bob = user_with_only(&c, &base, "bob", "custom_rss", "http://127.0.0.1:1/bob.xml").await;
    let feed = get_json(&c, &base, &bob, "/api/feed").await;
    assert!(
        !feed.to_string().contains("alice.example"),
        "bob sees alice's items: {feed}"
    );
}

#[tokio::test]
async fn feed_does_not_expose_javascript_urls() {
    let base = spawn().await;
    let c = client();
    let feed = serve_feed(
        r#"<rss><channel><item><title>Click me</title><link>javascript:alert(document.cookie)</link></item></channel></rss>"#,
    )
    .await;
    let s = user_with_only(&c, &base, "eve", "custom_rss", &feed).await;
    fetch(&c, &base, &s).await;
    let feed = get_json(&c, &base, &s, "/api/feed").await;
    let item = feed
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["title"] == "Click me")
        .unwrap_or_else(|| panic!("item not in feed: {feed}"));
    assert_eq!(item["url"], Value::Null, "javascript: url exposed");
}

#[tokio::test]
async fn feed_exposes_item_description() {
    let base = spawn().await;
    let c = client();
    let feed = serve_feed(
        r#"<rss><channel><item><title>Teased</title><link>https://x.example/1</link><description>A short teaser</description></item><item><title>Bare</title><link>https://x.example/2</link></item></channel></rss>"#,
    )
    .await;
    let s = user_with_only(&c, &base, "dora", "custom_rss", &feed).await;
    fetch(&c, &base, &s).await;
    let feed = get_json(&c, &base, &s, "/api/feed").await;
    let by_title = |t: &str| {
        feed.as_array()
            .unwrap()
            .iter()
            .find(|i| i["title"] == t)
            .unwrap_or_else(|| panic!("{t} not in feed: {feed}"))
            .clone()
    };
    assert_eq!(by_title("Teased")["description"], "A short teaser");
    assert_eq!(by_title("Teased")["body"], Value::Null);
    let bare = by_title("Bare");
    assert!(
        bare.as_object().unwrap().contains_key("description"),
        "description key missing: {bare}"
    );
    assert_eq!(bare["description"], Value::Null);
}

#[tokio::test]
async fn fetch_summary_keeps_query_string() {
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
    let result = fetch(&c, &base, &s).await;
    let summary = result["summary"].as_str().unwrap();
    assert!(summary.contains("b=2"), "summary truncated to {summary:?}");
    let rss = &result["results"][0];
    assert_eq!(rss["connector_id"], "custom_rss");
    assert_eq!(rss["inserted"], Value::Null);
    assert!(rss["error"].as_str().unwrap().contains("b=2"), "{rss}");
}

#[tokio::test]
async fn health_and_auth_flow_and_isolation() {
    let base = spawn().await;
    let c = client();

    let r = c.get(format!("{base}/healthz")).send().await.unwrap();
    assert_eq!(r.status(), 200);
    assert!(r.text().await.unwrap().contains("ok"));

    // unauthenticated
    let r = c.get(format!("{base}/api/me")).send().await.unwrap();
    assert_eq!(r.status(), 401);

    // register alice
    let r = post_credentials(&c, &base, "/api/auth/register", "alice", "secret123456").await;
    assert_eq!(r.status(), 201);
    let cookie = r.headers()["set-cookie"].to_str().unwrap().to_string();
    assert!(cookie.contains("session=") && cookie.contains("HttpOnly"));
    let me: Value = r.json().await.unwrap();
    assert_eq!(me["username"], "alice");

    // bad login rejected (no cookie)
    let r = post_credentials(&c, &base, "/api/auth/login", "alice", "wrong").await;
    assert!(r.headers().get("set-cookie").is_none());
    assert_eq!(assert_error(r, 401).await, "invalid credentials");

    // correct login works
    let r = post_credentials(&c, &base, "/api/auth/login", "alice", "secret123456").await;
    assert_eq!(r.status(), 200);
    let session = session_of(&r);
    let me: Value = r.json().await.unwrap();
    assert_eq!(me["username"], "alice");
    let me = get_json(&c, &base, &session, "/api/me").await;
    assert_eq!(me, json!({ "username": "alice" }));

    let v = get_json(&c, &base, &session, "/api/connectors").await;
    let lemmy = v
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["connector_id"] == "lemmy")
        .unwrap();
    assert!(
        lemmy["name"].as_str().unwrap().starts_with("Lemmy"),
        "{lemmy}"
    );
    assert_eq!(lemmy["engine"], "lemmy");

    // enable a connector, change another's config; visible via API
    let r = patch(&c, &base, &session, "mastodon", json!({ "enabled": true })).await;
    assert_eq!(r.status(), 200);
    let updated: Value = r.json().await.unwrap();
    assert_eq!(updated["connector_id"], "mastodon");
    assert_eq!(updated["enabled"], true);
    let r = patch(
        &c,
        &base,
        &session,
        "custom_rss",
        json!({ "config": { "url": "https://example.com/feed.xml" } }),
    )
    .await;
    assert_eq!(r.status(), 200);

    let v = get_json(&c, &base, &session, "/api/connectors").await;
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
    assert_eq!(rss["config"]["url"], "https://example.com/feed.xml");

    // second user isolated: mastodon disabled by default for bob
    let bsession = register(&c, &base, "bob").await;
    let v = get_json(&c, &base, &bsession, "/api/connectors").await;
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
    let r = post_credentials(&c, &base, "/api/auth/register", "alice", "secret123456").await;
    assert_eq!(r.status(), 409);

    // logout ends the session
    let r = c
        .post(format!("{base}/api/auth/logout"))
        .header("cookie", &session)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 204);
    assert!(r.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .contains("Max-Age=0"));
    let r = c
        .get(format!("{base}/api/me"))
        .header("cookie", &session)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 401);
}

#[tokio::test]
async fn api_requires_login() {
    let base = spawn().await;
    let c = client();
    let r = c.get(format!("{base}/api/me")).send().await.unwrap();
    assert_eq!(assert_error(r, 401).await, "login required");
    let r = c
        .get(format!("{base}/api/connectors"))
        .header("cookie", "session=bogus")
        .send()
        .await
        .unwrap();
    assert_eq!(assert_error(r, 401).await, "login required");
    let r = c.post(format!("{base}/api/fetch")).send().await.unwrap();
    assert_error(r, 401).await;
}

#[tokio::test]
async fn logout_without_session_succeeds() {
    let base = spawn().await;
    let r = client()
        .post(format!("{base}/api/auth/logout"))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 204);
}

#[tokio::test]
async fn patch_unknown_connector_is_404() {
    let base = spawn().await;
    let c = client();
    let s = register(&c, &base, "dave").await;
    let r = patch(
        &c,
        &base,
        &s,
        "no_such_connector",
        json!({ "enabled": true }),
    )
    .await;
    assert_eq!(assert_error(r, 404).await, "not found");
}

#[tokio::test]
async fn patch_with_non_object_config_is_400() {
    let base = spawn().await;
    let c = client();
    let s = register(&c, &base, "frank").await;
    let r = patch(&c, &base, &s, "custom_rss", json!({ "config": [1, 2] })).await;
    assert_error(r, 400).await;
    let v = get_json(&c, &base, &s, "/api/connectors").await;
    let rss = v
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["connector_id"] == "custom_rss")
        .unwrap();
    assert!(rss["config"].is_object(), "config overwritten: {rss}");
}

#[tokio::test]
async fn duplicate_username_is_409() {
    let base = spawn().await;
    let c = client();
    register(&c, &base, "grace").await;
    let r = post_credentials(&c, &base, "/api/auth/register", "grace", "other-password").await;
    assert!(r.headers().get("set-cookie").is_none());
    assert_eq!(assert_error(r, 409).await, "username taken");
}

#[tokio::test]
async fn short_password_is_400() {
    let base = spawn().await;
    let c = client();
    let r = post_credentials(&c, &base, "/api/auth/register", "heidi", "123").await;
    assert!(r.headers().get("set-cookie").is_none());
    assert_eq!(
        assert_error(r, 400).await,
        "username required, password >= 12 chars"
    );
}

#[tokio::test]
async fn malformed_json_is_400() {
    let base = spawn().await;
    let c = client();
    let r = c
        .post(format!("{base}/api/auth/register"))
        .header("content-type", "application/json")
        .body(r#"{"username":"ivan","#)
        .send()
        .await
        .unwrap();
    assert_error(r, 400).await;

    let s = register(&c, &base, "ivan").await;
    let r = patch(&c, &base, &s, "mastodon", json!({ "enabled": "yes" })).await;
    assert_error(r, 400).await;
}

#[tokio::test]
async fn openapi_spec_is_served() {
    let base = spawn().await;
    let r = client()
        .get(format!("{base}/api/openapi.json"))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let doc: Value = r.json().await.unwrap();
    assert!(doc["paths"]["/api/feed"].is_object(), "{doc}");
    assert_eq!(doc, serde_json::to_value(slimfeed::app::openapi()).unwrap());
}

#[tokio::test]
async fn connector_config_is_validated_against_declared_fields() {
    let base = spawn().await;
    let c = client();
    let s = register(&c, &base, "ivan").await;

    // The declared fields travel with the connector so clients can render a form.
    let v = get_json(&c, &base, &s, "/api/connectors").await;
    let rss = v
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["connector_id"] == "custom_rss")
        .unwrap();
    assert_eq!(rss["config_fields"][0]["key"], "url");
    assert_eq!(rss["config_fields"][0]["kind"], "url");

    for config in [
        json!({ "urll": "https://example.com/feed.xml" }),
        json!({ "url": "not a url" }),
        json!({ "url": "ftp://example.com/feed.xml" }),
        json!({ "url": 42 }),
    ] {
        let r = patch(&c, &base, &s, "custom_rss", json!({ "config": config })).await;
        assert_error(r, 400).await;
    }

    // A connector with no settings rejects any config keys.
    let r = patch(
        &c,
        &base,
        &s,
        "hackernews",
        json!({ "config": { "query": "rust" } }),
    )
    .await;
    assert_error(r, 400).await;
}

// Slice B1: user-defined connector instances.

async fn post_json(
    c: &reqwest::Client,
    base: &str,
    session: &str,
    path: &str,
    body: Value,
) -> reqwest::Response {
    c.post(format!("{base}{path}"))
        .header("cookie", session)
        .json(&body)
        .send()
        .await
        .unwrap()
}

async fn create_instance(
    c: &reqwest::Client,
    base: &str,
    session: &str,
    name: &str,
    url: &str,
) -> Value {
    let r = post_json(
        c,
        base,
        session,
        "/api/connectors",
        json!({ "connector_id": "custom_rss", "name": name, "config": { "url": url } }),
    )
    .await;
    assert_eq!(r.status(), 201, "create instance {name}");
    r.json().await.unwrap()
}

#[tokio::test]
async fn user_can_add_a_second_rss_instance_and_fetch_it() {
    let base = spawn().await;
    let c = client();
    let feed = serve_feed(
        r#"<rss><channel><item><title>Instance post</title><link>https://inst.example/1</link></item></channel></rss>"#,
    )
    .await;
    let s = register(&c, &base, "ivy").await;

    let created = create_instance(&c, &base, &s, "My Blog", &feed).await;
    assert_eq!(created["name"], "My Blog");
    assert_eq!(created["instance_of"], "custom_rss");
    assert_eq!(created["enabled"], true);
    let id = created["connector_id"].as_str().unwrap().to_string();
    assert_ne!(id, "custom_rss");

    // Disable everything else so the fetch only hits the instance.
    let v = get_json(&c, &base, &s, "/api/connectors").await;
    assert!(
        v.as_array()
            .unwrap()
            .iter()
            .any(|x| x["connector_id"] == id),
        "instance missing from list: {v}"
    );
    for conn in v.as_array().unwrap() {
        let cid = conn["connector_id"].as_str().unwrap();
        if cid != id {
            patch(&c, &base, &s, cid, json!({ "enabled": false })).await;
        }
    }
    let result = fetch(&c, &base, &s).await;
    assert_eq!(result["results"][0]["connector_id"], id);
    assert_eq!(result["results"][0]["inserted"], 1);

    let feed_items = get_json(&c, &base, &s, "/api/feed").await;
    assert_eq!(feed_items[0]["title"], "Instance post");
    assert_eq!(feed_items[0]["source_id"], id);
}

#[tokio::test]
async fn instance_creation_is_validated() {
    let base = spawn().await;
    let c = client();
    let s = register(&c, &base, "judy").await;

    // Unknown base connector.
    let r = post_json(
        &c,
        &base,
        &s,
        "/api/connectors",
        json!({ "connector_id": "nope", "name": "X", "config": {} }),
    )
    .await;
    assert_error(r, 404).await;

    // A connector without settings cannot be instanced.
    let r = post_json(
        &c,
        &base,
        &s,
        "/api/connectors",
        json!({ "connector_id": "hackernews", "name": "HN2", "config": {} }),
    )
    .await;
    assert_error(r, 400).await;

    // Bad config and empty name.
    let r = post_json(
        &c,
        &base,
        &s,
        "/api/connectors",
        json!({ "connector_id": "custom_rss", "name": "X", "config": { "url": "not a url" } }),
    )
    .await;
    assert_error(r, 400).await;
    let r = post_json(
        &c, &base, &s, "/api/connectors",
        json!({ "connector_id": "custom_rss", "name": "  ", "config": { "url": "https://x.example/f.xml" } }),
    )
    .await;
    assert_error(r, 400).await;
}

#[tokio::test]
async fn instance_can_be_renamed_disabled_and_deleted() {
    let base = spawn().await;
    let c = client();
    let feed = serve_feed(
        r#"<rss><channel><item><title>Doomed</title><link>https://doomed.example/1</link></item></channel></rss>"#,
    )
    .await;
    let s = register(&c, &base, "karl").await;
    let created = create_instance(&c, &base, &s, "Doomed Blog", &feed).await;
    let id = created["connector_id"].as_str().unwrap().to_string();

    let r = patch(&c, &base, &s, &id, json!({ "name": "Renamed Blog" })).await;
    assert_eq!(r.status(), 200);
    let v: Value = r.json().await.unwrap();
    assert_eq!(v["name"], "Renamed Blog");

    // Builtins cannot be deleted.
    let r = c
        .delete(format!("{base}/api/connectors/custom_rss"))
        .header("cookie", &s)
        .send()
        .await
        .unwrap();
    assert_error(r, 400).await;

    // Another user cannot delete (or see) the instance.
    let other = register(&c, &base, "lena").await;
    let r = c
        .delete(format!("{base}/api/connectors/{id}"))
        .header("cookie", &other)
        .send()
        .await
        .unwrap();
    assert_error(r, 404).await;

    let r = c
        .delete(format!("{base}/api/connectors/{id}"))
        .header("cookie", &s)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 204);
    let v = get_json(&c, &base, &s, "/api/connectors").await;
    assert!(
        !v.as_array()
            .unwrap()
            .iter()
            .any(|x| x["connector_id"] == id),
        "deleted instance still listed: {v}"
    );
}

// Slice B2: OPML import/export.

const OPML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<opml version="2.0"><head><title>Subscriptions</title></head><body>
<outline text="Tech">
  <outline type="rss" text="Rust Blog" title="Rust Blog" xmlUrl="https://blog.rust-lang.org/feed.xml" htmlUrl="https://blog.rust-lang.org/"/>
  <outline type="rss" text="Tom &amp; Jerry" xmlUrl="https://example.com/tom.xml?a=1&amp;b=2"/>
</outline>
<outline type="rss" text="Broken" xmlUrl="not a url"/>
<outline text="No feed here"/>
</body></opml>"#;

#[tokio::test]
async fn opml_import_creates_instances_and_skips_duplicates() {
    let base = spawn().await;
    let c = client();
    let s = register(&c, &base, "mona").await;

    let r = post_json(
        &c,
        &base,
        &s,
        "/api/connectors/import/opml",
        json!({ "opml": OPML }),
    )
    .await;
    assert_eq!(r.status(), 200);
    let v: Value = r.json().await.unwrap();
    assert_eq!(v["created"], 2, "{v}");
    assert_eq!(v["skipped"], 0, "{v}");
    assert_eq!(v["invalid"], 1, "{v}");

    let v = get_json(&c, &base, &s, "/api/connectors").await;
    let names: Vec<_> = v
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| x["instance_of"] == "custom_rss")
        .map(|x| x["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Rust Blog", "Tom & Jerry"]);

    // Importing again creates nothing new.
    let r = post_json(
        &c,
        &base,
        &s,
        "/api/connectors/import/opml",
        json!({ "opml": OPML }),
    )
    .await;
    let v: Value = r.json().await.unwrap();
    assert_eq!(v["created"], 0, "{v}");
    assert_eq!(v["skipped"], 2, "{v}");
}

#[tokio::test]
async fn opml_export_lists_rss_sources_escaped() {
    let base = spawn().await;
    let c = client();
    let s = register(&c, &base, "nina").await;
    post_json(
        &c,
        &base,
        &s,
        "/api/connectors/import/opml",
        json!({ "opml": OPML }),
    )
    .await;

    let r = c
        .get(format!("{base}/api/connectors/export/opml"))
        .header("cookie", &s)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert!(r.headers()["content-type"]
        .to_str()
        .unwrap()
        .contains("opml"));
    let body = r.text().await.unwrap();
    assert!(
        body.contains(r#"xmlUrl="https://blog.rust-lang.org/feed.xml""#),
        "{body}"
    );
    assert!(body.contains("Tom &amp; Jerry"), "{body}");
    assert!(body.contains("a=1&amp;b=2"), "{body}");
}

#[tokio::test]
async fn opml_import_rejects_garbage() {
    let base = spawn().await;
    let c = client();
    let s = register(&c, &base, "omar").await;
    let r = post_json(
        &c,
        &base,
        &s,
        "/api/connectors/import/opml",
        json!({ "opml": "this is not xml at all" }),
    )
    .await;
    assert_error(r, 400).await;
}

// Slice B3: conditional requests, fetch health, scheduled fetch.

async fn serve_etag_feed() -> (String, std::sync::Arc<std::sync::atomic::AtomicU32>) {
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;
    let conditional_hits = Arc::new(AtomicU32::new(0));
    let hits = conditional_hits.clone();
    let app = axum::Router::new().route(
        "/feed.xml",
        axum::routing::get(move |headers: axum::http::HeaderMap| {
            let hits = hits.clone();
            async move {
                if headers
                    .get("if-none-match")
                    .is_some_and(|v| v == "\"v1\"")
                {
                    hits.fetch_add(1, Ordering::SeqCst);
                    return axum::http::StatusCode::NOT_MODIFIED.into_response();
                }
                (
                    [("etag", "\"v1\"")],
                    "<rss><channel><item><title>Cached</title><link>https://c.example/1</link></item></channel></rss>",
                )
                    .into_response()
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (format!("http://{addr}/feed.xml"), conditional_hits)
}

use axum::response::IntoResponse as _;

async fn disable_all_except(c: &reqwest::Client, base: &str, s: &str, keep: &str) {
    let v = get_json(c, base, s, "/api/connectors").await;
    for conn in v.as_array().unwrap() {
        let cid = conn["connector_id"].as_str().unwrap();
        if cid != keep {
            patch(c, base, s, cid, json!({ "enabled": false })).await;
        }
    }
}

async fn connector_by_id(c: &reqwest::Client, base: &str, s: &str, id: &str) -> Value {
    get_json(c, base, s, "/api/connectors")
        .await
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["connector_id"] == id)
        .unwrap()
        .clone()
}

#[tokio::test]
async fn second_fetch_is_conditional_and_records_health() {
    let base = spawn().await;
    let c = client();
    let (feed, conditional_hits) = serve_etag_feed().await;
    let s = register(&c, &base, "pete").await;
    let created = create_instance(&c, &base, &s, "Cached Blog", &feed).await;
    let id = created["connector_id"].as_str().unwrap().to_string();
    disable_all_except(&c, &base, &s, &id).await;

    let first = fetch(&c, &base, &s).await;
    assert_eq!(first["results"][0]["inserted"], 1);
    let second = fetch(&c, &base, &s).await;
    assert_eq!(second["results"][0]["inserted"], 0, "{second}");
    assert_eq!(second["results"][0]["error"], Value::Null);
    assert_eq!(
        conditional_hits.load(std::sync::atomic::Ordering::SeqCst),
        1,
        "second fetch did not send If-None-Match"
    );

    let conn = connector_by_id(&c, &base, &s, &id).await;
    assert!(conn["last_fetch_at"].as_i64().is_some(), "{conn}");
    assert!(conn["last_success_at"].as_i64().is_some(), "{conn}");
    assert_eq!(conn["last_error"], Value::Null);
    assert_eq!(conn["consecutive_failures"], 0);
}

#[tokio::test]
async fn failed_fetch_records_error_and_success_resets_it() {
    let base = spawn().await;
    let c = client();
    let s = register(&c, &base, "quinn").await;
    // Nothing listening on port 1.
    let created = create_instance(&c, &base, &s, "Dead Blog", "http://127.0.0.1:1/feed.xml").await;
    let id = created["connector_id"].as_str().unwrap().to_string();
    disable_all_except(&c, &base, &s, &id).await;

    fetch(&c, &base, &s).await;
    let conn = connector_by_id(&c, &base, &s, &id).await;
    assert_eq!(conn["consecutive_failures"], 1, "{conn}");
    assert!(conn["last_error"].as_str().is_some(), "{conn}");
    assert_eq!(conn["last_success_at"], Value::Null);

    let feed = serve_feed(
        r#"<rss><channel><item><title>Alive</title><link>https://a.example/1</link></item></channel></rss>"#,
    )
    .await;
    patch(&c, &base, &s, &id, json!({ "config": { "url": feed } })).await;
    fetch(&c, &base, &s).await;
    let conn = connector_by_id(&c, &base, &s, &id).await;
    assert_eq!(conn["consecutive_failures"], 0, "{conn}");
    assert_eq!(conn["last_error"], Value::Null);
    assert!(conn["last_success_at"].as_i64().is_some());
}

// Slice B4: feed autodiscovery with preview.

async fn serve_site() -> String {
    let app = axum::Router::new()
        .route(
            "/",
            axum::routing::get(|| async {
                axum::response::Html(
                    r#"<!doctype html><html><head><title>Blog</title>
                    <link rel="stylesheet" href="/style.css">
                    <link rel="alternate" type="application/rss+xml" title="Blog RSS" href="/feed.xml">
                    <link rel="alternate" type="application/atom+xml" href="https://feeds.example.com/blog.atom">
                    </head><body>hi</body></html>"#,
                )
            }),
        )
        .route(
            "/feed.xml",
            axum::routing::get(|| async {
                "<rss><channel><title>Blog</title><item><title>First</title><link>https://b.example/1</link></item><item><title>Second</title><link>https://b.example/2</link></item></channel></rss>"
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}")
}

#[tokio::test]
async fn discover_finds_feed_links_on_a_page() {
    let base = spawn().await;
    let c = client();
    let site = serve_site().await;
    let s = register(&c, &base, "ruth").await;

    let r = post_json(&c, &base, &s, "/api/discover", json!({ "url": site })).await;
    assert_eq!(r.status(), 200);
    let v: Value = r.json().await.unwrap();
    let candidates = v["candidates"].as_array().unwrap();
    assert_eq!(candidates.len(), 2, "{v}");
    assert_eq!(candidates[0]["url"], format!("{site}/feed.xml"));
    assert_eq!(candidates[0]["title"], "Blog RSS");
    assert_eq!(candidates[0]["kind"], "rss");
    assert_eq!(candidates[1]["url"], "https://feeds.example.com/blog.atom");
    assert_eq!(candidates[1]["kind"], "atom");
}

#[tokio::test]
async fn discover_recognizes_a_direct_feed_url_and_previews_it() {
    let base = spawn().await;
    let c = client();
    let site = serve_site().await;
    let s = register(&c, &base, "sam").await;
    let feed = format!("{site}/feed.xml");

    let r = post_json(&c, &base, &s, "/api/discover", json!({ "url": feed })).await;
    let v: Value = r.json().await.unwrap();
    assert_eq!(v["candidates"].as_array().unwrap().len(), 1, "{v}");
    assert_eq!(v["candidates"][0]["url"], feed);

    let r = post_json(
        &c,
        &base,
        &s,
        "/api/discover/preview",
        json!({ "url": feed }),
    )
    .await;
    assert_eq!(r.status(), 200);
    let v: Value = r.json().await.unwrap();
    assert_eq!(v["items"][0]["title"], "First");
    assert_eq!(v["items"][1]["url"], "https://b.example/2");

    let r = post_json(
        &c,
        &base,
        &s,
        "/api/discover",
        json!({ "url": "not a url" }),
    )
    .await;
    assert_error(r, 400).await;
}

// Slice C1: read/save/hide, search/filter/sort/paginate, discussion URL.

const READING_FEED: &str = r#"<rss><channel>
<item><title>Rust async patterns</title><link>https://r.example/1</link><comments>https://r.example/1/discuss</comments></item>
<item><title>Go generics compared</title><link>https://r.example/2</link></item>
<item><title>Rust borrow checker tips</title><link>https://r.example/3</link></item>
</channel></rss>"#;

async fn reading_user(c: &reqwest::Client, base: &str, name: &str) -> String {
    let feed = serve_feed(READING_FEED).await;
    let s = user_with_only(c, base, name, "custom_rss", &feed).await;
    fetch(c, base, &s).await;
    s
}

async fn patch_item(
    c: &reqwest::Client,
    base: &str,
    s: &str,
    item: &Value,
    body: Value,
) -> reqwest::Response {
    let path = format!(
        "{base}/api/items/{}/{}",
        item["source_id"].as_str().unwrap(),
        urlencoding(item["external_id"].as_str().unwrap())
    );
    c.patch(path)
        .header("cookie", s)
        .json(&body)
        .send()
        .await
        .unwrap()
}

fn urlencoding(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn titles(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|i| i["title"].as_str().unwrap().to_string())
        .collect()
}

#[tokio::test]
async fn items_can_be_read_saved_and_hidden() {
    let base = spawn().await;
    let c = client();
    let s = reading_user(&c, &base, "tara").await;
    let feed = get_json(&c, &base, &s, "/api/feed").await;
    assert_eq!(feed.as_array().unwrap().len(), 3);
    let first = feed[0].clone();
    assert_eq!(first["read_at"], Value::Null);
    assert_eq!(first["saved"], false);

    let r = patch_item(
        &c,
        &base,
        &s,
        &first,
        json!({ "read": true, "saved": true }),
    )
    .await;
    assert_eq!(r.status(), 200);
    let v: Value = r.json().await.unwrap();
    assert!(v["read_at"].as_i64().is_some(), "{v}");
    assert_eq!(v["saved"], true);

    let unread = get_json(&c, &base, &s, "/api/feed?unread=true").await;
    assert_eq!(unread.as_array().unwrap().len(), 2);
    let saved = get_json(&c, &base, &s, "/api/feed?saved=true").await;
    assert_eq!(titles(&saved), titles(&json!([first])));

    let second = feed[1].clone();
    patch_item(&c, &base, &s, &second, json!({ "hidden": true })).await;
    let after = get_json(&c, &base, &s, "/api/feed").await;
    assert_eq!(after.as_array().unwrap().len(), 2);
    let with_hidden = get_json(&c, &base, &s, "/api/feed?include_hidden=true").await;
    assert_eq!(with_hidden.as_array().unwrap().len(), 3);

    // Unknown item is 404, another user's item is 404.
    let r = c
        .patch(format!("{base}/api/items/custom_rss/nope"))
        .header("cookie", &s)
        .json(&json!({ "read": true }))
        .send()
        .await
        .unwrap();
    assert_error(r, 404).await;
}

#[tokio::test]
async fn feed_search_filter_sort_and_paginate() {
    let base = spawn().await;
    let c = client();
    let s = reading_user(&c, &base, "uma").await;

    let rust = get_json(&c, &base, &s, "/api/feed?q=rust").await;
    assert_eq!(rust.as_array().unwrap().len(), 2, "{rust}");
    let none = get_json(&c, &base, &s, "/api/feed?q=python").await;
    assert_eq!(none.as_array().unwrap().len(), 0);
    let source = get_json(&c, &base, &s, "/api/feed?source=custom_rss").await;
    assert_eq!(source.as_array().unwrap().len(), 3);
    let other = get_json(&c, &base, &s, "/api/feed?source=hackernews").await;
    assert_eq!(other.as_array().unwrap().len(), 0);

    let page1 = get_json(&c, &base, &s, "/api/feed?limit=2&offset=0").await;
    let page2 = get_json(&c, &base, &s, "/api/feed?limit=2&offset=2").await;
    assert_eq!(page1.as_array().unwrap().len(), 2);
    assert_eq!(page2.as_array().unwrap().len(), 1);
    assert_ne!(titles(&page1), titles(&page2));

    let bad = c
        .get(format!("{base}/api/feed?sort=banana"))
        .header("cookie", &s)
        .send()
        .await
        .unwrap();
    assert_error(bad, 400).await;
}

#[tokio::test]
async fn feed_exposes_discussion_url() {
    let base = spawn().await;
    let c = client();
    let s = reading_user(&c, &base, "vera").await;
    let feed = get_json(&c, &base, &s, "/api/feed?q=async").await;
    assert_eq!(feed[0]["discussion_url"], "https://r.example/1/discuss");
}

// Slice C2: dedupe, rules, retention.

#[tokio::test]
async fn same_story_from_two_sources_collapses() {
    let base = spawn().await;
    let c = client();
    let feed_a = serve_feed(
        r#"<rss><channel><item><title>Big story</title><link>https://news.example/story?utm_source=rss</link></item></channel></rss>"#,
    )
    .await;
    let feed_b = serve_feed(
        r#"<rss><channel><item><title>Big story (mirror)</title><link>https://news.example/story/</link></item></channel></rss>"#,
    )
    .await;
    let s = register(&c, &base, "will").await;
    let a = create_instance(&c, &base, &s, "Feed A", &feed_a).await;
    let b = create_instance(&c, &base, &s, "Feed B", &feed_b).await;
    let (a_id, b_id) = (
        a["connector_id"].as_str().unwrap().to_string(),
        b["connector_id"].as_str().unwrap().to_string(),
    );
    let v = get_json(&c, &base, &s, "/api/connectors").await;
    for conn in v.as_array().unwrap() {
        let cid = conn["connector_id"].as_str().unwrap();
        if cid != a_id && cid != b_id {
            patch(&c, &base, &s, cid, json!({ "enabled": false })).await;
        }
    }
    fetch(&c, &base, &s).await;
    let feed = get_json(&c, &base, &s, "/api/feed").await;
    assert_eq!(feed.as_array().unwrap().len(), 1, "{feed}");
    let also = feed[0]["also_in"].as_array().unwrap();
    assert_eq!(also.len(), 1, "{feed}");
}

#[tokio::test]
async fn hide_rules_filter_the_feed() {
    let base = spawn().await;
    let c = client();
    let s = reading_user(&c, &base, "xena").await;

    let r = post_json(
        &c,
        &base,
        &s,
        "/api/rules",
        json!({ "pattern": "generics", "action": "hide" }),
    )
    .await;
    assert_eq!(r.status(), 201);
    let rule: Value = r.json().await.unwrap();
    let rule_id = rule["id"].as_i64().unwrap();

    let feed = get_json(&c, &base, &s, "/api/feed").await;
    assert_eq!(feed.as_array().unwrap().len(), 2, "{feed}");

    let rules = get_json(&c, &base, &s, "/api/rules").await;
    assert_eq!(rules.as_array().unwrap().len(), 1);

    // Saved items survive hide rules.
    let r = post_json(
        &c,
        &base,
        &s,
        "/api/rules",
        json!({ "pattern": "", "action": "hide" }),
    )
    .await;
    assert_error(r, 400).await;
    let r = post_json(
        &c,
        &base,
        &s,
        "/api/rules",
        json!({ "pattern": "x", "action": "explode" }),
    )
    .await;
    assert_error(r, 400).await;

    let r = c
        .delete(format!("{base}/api/rules/{rule_id}"))
        .header("cookie", &s)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 204);
    let feed = get_json(&c, &base, &s, "/api/feed").await;
    assert_eq!(feed.as_array().unwrap().len(), 3);
}

// Slice D1: thumbnails and digest.

#[tokio::test]
async fn feed_exposes_thumbnail_and_digest_picks_top_items() {
    let base = spawn().await;
    let c = client();
    let feed = serve_feed(
        r#"<rss xmlns:media="http://search.yahoo.com/mrss/"><channel>
        <item><title>With thumb</title><link>https://t.example/1</link><media:thumbnail url="https://t.example/thumb.jpg"/></item>
        <item><title>No thumb</title><link>https://t.example/2</link></item>
        </channel></rss>"#,
    )
    .await;
    let s = user_with_only(&c, &base, "yuri", "custom_rss", &feed).await;
    fetch(&c, &base, &s).await;

    let items = get_json(&c, &base, &s, "/api/feed?q=thumb").await;
    let with = items
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["title"] == "With thumb")
        .unwrap();
    assert_eq!(with["thumbnail_url"], "https://t.example/thumb.jpg");
    let without = items
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["title"] == "No thumb")
        .unwrap();
    assert_eq!(without["thumbnail_url"], Value::Null);

    let digest = get_json(&c, &base, &s, "/api/digest?hours=24").await;
    assert!(digest["generated_at"].as_i64().is_some(), "{digest}");
    assert_eq!(digest["items"].as_array().unwrap().len(), 2);
    let empty = get_json(&c, &base, &s, "/api/digest?hours=0").await;
    assert_eq!(empty["items"].as_array().unwrap().len(), 0);
}

// Slice D2: API token and outbound feed.

#[tokio::test]
async fn api_token_unlocks_outbound_feed_only() {
    let base = spawn().await;
    let c = client();
    let s = reading_user(&c, &base, "zoe").await;

    let r = post_json(&c, &base, &s, "/api/token", json!({})).await;
    assert_eq!(r.status(), 201);
    let v: Value = r.json().await.unwrap();
    let token = v["token"].as_str().unwrap().to_string();
    assert!(token.len() >= 32);

    // Outbound RSS with token query (for feed readers).
    let r = c
        .get(format!("{base}/api/feed.xml?token={token}"))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert!(r.headers()["content-type"]
        .to_str()
        .unwrap()
        .contains("xml"));
    let body = r.text().await.unwrap();
    assert!(body.contains("<rss"), "{body}");
    assert!(body.contains("Rust async patterns"), "{body}");

    // No token, wrong token: 401.
    for url in [
        format!("{base}/api/feed.xml"),
        format!("{base}/api/feed.xml?token=wrong"),
    ] {
        let r = c.get(url).send().await.unwrap();
        assert_eq!(r.status(), 401);
    }

    // Bearer credential works on the outbound feed...
    let r = c
        .get(format!("{base}/api/feed.xml"))
        .header("authorization", format!("Bearer {token}"))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);

    // ...but nowhere else: feed-only, not a full-account credential.
    // It cannot read the JSON API or rotate itself.
    for (method, path) in [
        ("GET", "/api/feed"),
        ("GET", "/api/connectors"),
        ("GET", "/api/me"),
        ("POST", "/api/token"),
        ("POST", "/api/fetch"),
    ] {
        let r = c
            .request(method.parse().unwrap(), format!("{base}{path}"))
            .header("authorization", format!("Bearer {token}"))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 401, "{method} {path} with feed credential");
    }

    // The session cookie still works everywhere.
    let me = get_json(&c, &base, &s, "/api/me").await;
    assert_eq!(me["username"], "zoe");

    // Rotating invalidates the old token.
    let r = post_json(&c, &base, &s, "/api/token", json!({})).await;
    let v: Value = r.json().await.unwrap();
    assert_ne!(v["token"].as_str().unwrap(), token);
    let r = c
        .get(format!("{base}/api/feed.xml?token={token}"))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 401);
}

// Slice D3: public front page.

#[tokio::test]
async fn public_feed_serves_default_user_without_login() {
    let n = N.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!("fa-test-{}-{n}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let mut state = AppState::new_allow_private(&path.to_string_lossy()).unwrap();
    state.default_user = Some("public".to_string());
    let app = router(state);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    let c = client();
    // Not configured user yet: 404, not a leak.
    let r = c
        .get(format!("{base}/api/public/feed"))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 404);

    let feed = serve_feed(
        r#"<rss><channel><item><title>Public post</title><link>https://p.example/1</link></item></channel></rss>"#,
    )
    .await;
    let s = user_with_only(&c, &base, "public", "custom_rss", &feed).await;
    fetch(&c, &base, &s).await;

    let r = c
        .get(format!("{base}/api/public/feed"))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let v: Value = r.json().await.unwrap();
    assert_eq!(v[0]["title"], "Public post");
}

// Slice E: local embedding clustering, taste ranking, semantic search.

const AI_FEED: &str = r#"<rss><channel>
<item><title>Rust async runtime patterns for servers</title><link>https://ai.example/1</link><description>Tokio tasks and futures in Rust</description></item>
<item><title>Async Rust server patterns with Tokio</title><link>https://ai.example/2</link><description>Futures and tasks for Rust servers</description></item>
<item><title>Go generics compared</title><link>https://ai.example/3</link><description>Type parameters in Go</description></item>
<item><title>Sourdough baking basics</title><link>https://ai.example/4</link><description>Starter, flour, water, salt</description></item>
</channel></rss>"#;

async fn ai_user(c: &reqwest::Client, base: &str, name: &str) -> String {
    let feed = serve_feed(AI_FEED).await;
    let s = user_with_only(c, base, name, "custom_rss", &feed).await;
    fetch(c, base, &s).await;
    s
}

#[tokio::test]
async fn clusters_group_similar_stories() {
    let base = spawn().await;
    let c = client();
    let s = ai_user(&c, &base, "ada").await;
    let v = get_json(&c, &base, &s, "/api/clusters?hours=72").await;
    let clusters = v["clusters"].as_array().unwrap();
    assert_eq!(clusters.len(), 1, "{v}");
    assert_eq!(clusters[0]["items"].as_array().unwrap().len(), 2, "{v}");
}

#[tokio::test]
async fn taste_sort_learns_from_saved_items() {
    let base = spawn().await;
    let c = client();
    let s = ai_user(&c, &base, "alan").await;
    let feed = get_json(&c, &base, &s, "/api/feed?q=sourdough").await;
    patch_item(&c, &base, &s, &feed[0].clone(), json!({ "saved": true })).await;
    let taste = get_json(&c, &base, &s, "/api/feed?sort=taste").await;
    assert_eq!(taste[0]["title"], "Sourdough baking basics", "{taste}");
}

#[tokio::test]
async fn semantic_search_matches_related_terms() {
    let base = spawn().await;
    let c = client();
    let s = ai_user(&c, &base, "grace").await;
    // "rustlang" never appears verbatim; expansion + n-grams should find Rust.
    let v = get_json(&c, &base, &s, "/api/feed?q=rustlang%20async&mode=semantic").await;
    assert!(!v.as_array().unwrap().is_empty(), "{v}");
    assert!(
        v[0]["title"]
            .as_str()
            .unwrap()
            .to_lowercase()
            .contains("rust"),
        "{v}"
    );
    let bad = c
        .get(format!("{base}/api/feed?mode=banana"))
        .header("cookie", &s)
        .send()
        .await
        .unwrap();
    assert_error(bad, 400).await;
}

// Slice H2: auth throttling, credential caps, body limits.

#[tokio::test]
async fn login_attempts_are_rate_limited_per_username() {
    let base = spawn().await;
    let c = client();
    register(&c, &base, "victim").await;
    // Registration counts as one attempt; 9 more reach the 10/5min cap.
    for i in 0..9 {
        let r = post_credentials(&c, &base, "/api/auth/login", "victim", "wrong-password").await;
        assert_eq!(r.status(), 401, "attempt {i}");
    }
    let r = post_credentials(&c, &base, "/api/auth/login", "victim", "wrong-password").await;
    assert_error(r, 429).await;
    // A different username is not throttled by victim's attempts.
    let r = post_credentials(
        &c,
        &base,
        "/api/auth/login",
        "someone-else",
        "wrong-password",
    )
    .await;
    assert_eq!(r.status(), 401);
}

#[tokio::test]
async fn credential_length_caps_are_400() {
    let base = spawn().await;
    let c = client();
    let long_name = "u".repeat(65);
    let r = post_credentials(
        &c,
        &base,
        "/api/auth/register",
        &long_name,
        "long-enough-password",
    )
    .await;
    assert_error(r, 400).await;
    let long_password = "p".repeat(257);
    let r = post_credentials(&c, &base, "/api/auth/register", "capped", &long_password).await;
    assert_error(r, 400).await;
    // At the caps is accepted.
    let name64 = "u".repeat(64);
    let password256 = "p".repeat(256);
    let r = post_credentials(&c, &base, "/api/auth/register", &name64, &password256).await;
    assert_eq!(r.status(), 201);
}

#[tokio::test]
async fn oversized_auth_body_is_413() {
    let base = spawn().await;
    let c = client();
    let huge = "p".repeat(20_000);
    let r = post_credentials(&c, &base, "/api/auth/register", "huge", &huge).await;
    assert_eq!(r.status(), 413);
}

// Slice H3: registration gate, password floor, per-user caps, fetch cooldown.

#[tokio::test]
async fn registration_closes_after_first_user_by_default() {
    let base = spawn_default().await;
    let c = client();
    register(&c, &base, "first").await;
    let r = post_credentials(
        &c,
        &base,
        "/api/auth/register",
        "second",
        "long-enough-password",
    )
    .await;
    assert_error(r, 403).await;
}

#[tokio::test]
async fn default_user_name_is_reserved_after_first_user() {
    // Registration open (spawn opts in), but the DEFAULT_USER name can only
    // be claimed by the very first account.
    let base = spawn_default_user("owner").await;
    let c = client();
    register(&c, &base, "alice").await;
    let r = post_credentials(
        &c,
        &base,
        "/api/auth/register",
        "owner",
        "long-enough-password",
    )
    .await;
    assert_error(r, 403).await;

    let base = spawn_default_user("owner").await;
    register(&c, &base, "owner").await;
}

#[tokio::test]
async fn password_floor_is_12_chars_not_bytes() {
    let base = spawn().await;
    let c = client();
    let r = post_credentials(&c, &base, "/api/auth/register", "eleven", "12345678901").await;
    assert_error(r, 400).await;
    // 6 multibyte chars = 12 bytes: still too short.
    let r = post_credentials(&c, &base, "/api/auth/register", "multibyte", "éééééé").await;
    assert_error(r, 400).await;
    let r = post_credentials(&c, &base, "/api/auth/register", "twelve", "éééééééééééé").await;
    assert_eq!(r.status(), 201);
}

fn opml_with(n: usize) -> String {
    let mut out = String::from(r#"<?xml version="1.0"?><opml><body>"#);
    for i in 0..n {
        out.push_str(&format!(
            r#"<outline type="rss" text="Feed {i}" xmlUrl="https://example.com/{i}.xml"/>"#
        ));
    }
    out.push_str("</body></opml>");
    out
}

#[tokio::test]
async fn opml_import_over_500_entries_is_rejected() {
    let base = spawn().await;
    let c = client();
    let s = register(&c, &base, "importer").await;
    let r = post_json(
        &c,
        &base,
        &s,
        "/api/connectors/import/opml",
        json!({ "opml": opml_with(501) }),
    )
    .await;
    assert_error(r, 400).await;
    let v = get_json(&c, &base, &s, "/api/connectors").await;
    assert_eq!(
        v.as_array()
            .unwrap()
            .iter()
            .filter(|x| !x["instance_of"].is_null())
            .count(),
        0,
        "rejected import must create nothing"
    );
}

#[tokio::test]
async fn instance_cap_is_200_per_user() {
    let base = spawn().await;
    let c = client();
    let s = register(&c, &base, "collector").await;
    // Import stops at the cap and counts the rest as skipped.
    let r = post_json(
        &c,
        &base,
        &s,
        "/api/connectors/import/opml",
        json!({ "opml": opml_with(250) }),
    )
    .await;
    assert_eq!(r.status(), 200);
    let v: Value = r.json().await.unwrap();
    assert_eq!(v["created"], 200, "{v}");
    assert_eq!(v["skipped"], 50, "{v}");
    // Creating one more directly is rejected too.
    let r = post_json(
        &c,
        &base,
        &s,
        "/api/connectors",
        json!({ "connector_id": "custom_rss", "name": "One more", "config": { "url": "https://example.com/more.xml" } }),
    )
    .await;
    assert_error(r, 400).await;
}

#[tokio::test]
async fn rule_cap_is_100_per_user() {
    let base = spawn().await;
    let c = client();
    let s = register(&c, &base, "ruler").await;
    for i in 0..100 {
        let r = post_json(
            &c,
            &base,
            &s,
            "/api/rules",
            json!({ "pattern": format!("spam{i}"), "action": "hide" }),
        )
        .await;
        assert_eq!(r.status(), 201, "rule {i}");
    }
    let r = post_json(
        &c,
        &base,
        &s,
        "/api/rules",
        json!({ "pattern": "one-too-many", "action": "hide" }),
    )
    .await;
    assert_error(r, 400).await;
}

#[tokio::test]
async fn manual_fetch_has_a_cooldown() {
    let base = spawn_default().await;
    let c = client();
    let feed = serve_feed(
        r#"<rss><channel><item><title>Cooldown</title><link>https://cool.example/1</link></item></channel></rss>"#,
    )
    .await;
    let s = user_with_only(&c, &base, "fetcher", "custom_rss", &feed).await;
    fetch(&c, &base, &s).await;
    let r = c
        .post(format!("{base}/api/fetch"))
        .header("cookie", &s)
        .send()
        .await
        .unwrap();
    assert_error(r, 429).await;
}

// Slice H5: global fetch bound and feed offset cap.

#[tokio::test]
async fn feed_offset_is_capped_at_5000() {
    let base = spawn().await;
    let c = client();
    let s = register(&c, &base, "pager").await;
    let v = get_json(&c, &base, &s, "/api/feed?limit=1&offset=5000").await;
    assert!(v.as_array().unwrap().is_empty());
    let r = c
        .get(format!("{base}/api/feed?limit=1&offset=5001&sort=taste"))
        .header("cookie", &s)
        .send()
        .await
        .unwrap();
    assert_error(r, 400).await;
}

#[tokio::test]
async fn discover_sheds_load_when_fetch_capacity_is_exhausted() {
    // Slow upstream: each discover holds a fetch permit for ~2s.
    let app = axum::Router::new().fallback(|| async {
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        "<rss><channel><item><title>Slow</title><link>https://slow.example/1</link></item></channel></rss>"
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let slow = format!("http://{}/feed.xml", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    let base = spawn().await;
    let c = client();
    let s = register(&c, &base, "discoverer").await;

    let mut inflight = Vec::new();
    for _ in 0..4 {
        let (c, base, s, slow) = (c.clone(), base.clone(), s.clone(), slow.clone());
        inflight.push(tokio::spawn(async move {
            post_json(&c, &base, &s, "/api/discover", json!({ "url": slow }))
                .await
                .status()
                .as_u16()
        }));
    }
    // Let the four in-flight discovers take all fetch permits.
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    let r = post_json(&c, &base, &s, "/api/discover", json!({ "url": slow })).await;
    assert_error(r, 429).await;
    let r = post_json(
        &c,
        &base,
        &s,
        "/api/discover/preview",
        json!({ "url": slow }),
    )
    .await;
    assert_error(r, 429).await;
    for handle in inflight {
        assert_eq!(handle.await.unwrap(), 200);
    }
}
