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
