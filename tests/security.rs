use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::Arc;

use feed_aggregator::app::{router, AppState};
use feed_aggregator::connectors::{is_public_ip, public_only};

const FEED: &str = r#"<rss><channel><item><title>Internal secret</title><link>https://internal.example/1</link></item></channel></rss>"#;

static N: AtomicU32 = AtomicU32::new(0);

async fn spawn(allow_private: bool) -> String {
    let n = N.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!("fa-sec-{}-{n}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let path = path.to_string_lossy();
    let state = if allow_private {
        AppState::new_allow_private(&path)
    } else {
        AppState::new(&path)
    };
    let app = router(state.unwrap());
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

/// Registers `name` with only `custom_rss` enabled, pointed at `url`; returns the
/// session cookie.
async fn user_with_custom_rss(c: &reqwest::Client, base: &str, name: &str, url: &str) -> String {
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
    for id in ["lemmy", "hackernews", "rss_bbc"] {
        c.post(format!("{base}/connectors/{id}/toggle"))
            .header("cookie", &session)
            .form(&[("x", "")])
            .send()
            .await
            .unwrap();
    }
    let cfg = serde_json::json!({ "url": url }).to_string();
    c.post(format!("{base}/connectors/custom_rss/config"))
        .header("cookie", &session)
        .form(&[("config", cfg.as_str())])
        .send()
        .await
        .unwrap();
    c.post(format!("{base}/connectors/custom_rss/toggle"))
        .header("cookie", &session)
        .form(&[("enabled", "on")])
        .send()
        .await
        .unwrap();
    session
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match (b[i], s.get(i + 1..i + 3).map(|h| u8::from_str_radix(h, 16))) {
            (b'%', Some(Ok(v))) => {
                out.push(v);
                i += 3;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Runs a fetch and returns (decoded fetch summary redirect location, feed JSON).
async fn fetch(c: &reqwest::Client, base: &str, session: &str) -> (String, serde_json::Value) {
    let r = c
        .post(format!("{base}/fetch"))
        .header("cookie", session)
        .send()
        .await
        .unwrap();
    let loc = percent_decode(r.headers()["location"].to_str().unwrap());
    let feed = c
        .get(format!("{base}/api/feed"))
        .header("cookie", session)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    (loc, feed)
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
        let (loc, feed) = fetch(&c, &base, &s).await;
        assert!(
            loc.contains("custom_rss:ERROR") && loc.contains("public"),
            "{url}: summary {loc}"
        );
        assert_eq!(feed, serde_json::json!([]), "{url}");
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
    let (loc, feed) = fetch(&c, &base, &s).await;
    assert!(loc.contains("custom_rss:1"), "summary {loc}");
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
