use serde_json::{json, Value};

use crate::parsers::*;

pub struct ConnectorDef {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub engine: &'static str,
    pub description: &'static str,
    pub default_enabled: bool,
    pub default_config: Value,
}

pub fn all() -> Vec<ConnectorDef> {
    vec![
        ConnectorDef {
            id: "lemmy",
            name: "Lemmy (lemmy.world)",
            category: "social/forum",
            engine: "lemmy",
            description: "Local posts from lemmy.world (keyless v3 API)",
            default_enabled: true,
            default_config: json!({"instance":"https://lemmy.world"}),
        },
        ConnectorDef {
            id: "lemmy_shitjustworks",
            name: "Lemmy (sh.itjust.works)",
            category: "social/forum",
            engine: "lemmy",
            description: "Local posts from sh.itjust.works",
            default_enabled: false,
            default_config: json!({"instance":"https://sh.itjust.works"}),
        },
        ConnectorDef {
            id: "hackernews",
            name: "Hacker News",
            category: "news/forum",
            engine: "hn",
            description: "Algolia front-page search (keyless)",
            default_enabled: true,
            default_config: json!({}),
        },
        ConnectorDef {
            id: "mastodon",
            name: "Mastodon (Fosstodon)",
            category: "social",
            engine: "mastodon",
            description: "Public timeline; instance configurable (mastodon.social requires auth)",
            default_enabled: false,
            default_config: json!({"instance":"https://fosstodon.org"}),
        },
        ConnectorDef {
            id: "bluesky",
            name: "Bluesky",
            category: "social",
            engine: "bluesky",
            description: "Public post search via api.bsky.app; query configurable",
            default_enabled: false,
            default_config: json!({"query":"technology"}),
        },
        ConnectorDef {
            id: "lobsters",
            name: "Lobsters",
            category: "forum",
            engine: "lobsters",
            description: "Hottest stories JSON (keyless)",
            default_enabled: false,
            default_config: json!({}),
        },
        ConnectorDef {
            id: "devto",
            name: "Dev.to",
            category: "blog",
            engine: "devto",
            description: "Latest articles API (keyless)",
            default_enabled: false,
            default_config: json!({}),
        },
        ConnectorDef {
            id: "github",
            name: "GitHub Repositories",
            category: "code",
            engine: "github",
            description: "Repo search by config query (unauth rate-limited)",
            default_enabled: false,
            default_config: json!({"query":"language:rust"}),
        },
        ConnectorDef {
            id: "stackexchange",
            name: "Stack Exchange",
            category: "qa",
            engine: "stackexchange",
            description: "StackOverflow newest activity (unauth throttled)",
            default_enabled: false,
            default_config: json!({}),
        },
        ConnectorDef {
            id: "wikipedia",
            name: "Wikipedia Recent Changes",
            category: "wiki",
            engine: "wikipedia",
            description: "Recent edits feed (keyless)",
            default_enabled: false,
            default_config: json!({}),
        },
        ConnectorDef {
            id: "arxiv",
            name: "arXiv",
            category: "papers",
            engine: "arxiv",
            description: "arXiv API search; query configurable",
            default_enabled: false,
            default_config: json!({"query":"rust programming"}),
        },
        ConnectorDef {
            id: "openalex",
            name: "OpenAlex",
            category: "papers",
            engine: "openalex",
            description: "Most recent scholarly works (keyless)",
            default_enabled: false,
            default_config: json!({}),
        },
        ConnectorDef {
            id: "discourse",
            name: "Discourse (Meta)",
            category: "forum",
            engine: "discourse",
            description: "latest.json of meta.discourse.org; instance configurable",
            default_enabled: false,
            default_config: json!({"instance":"https://meta.discourse.org"}),
        },
        ConnectorDef {
            id: "rss_bbc",
            name: "BBC News RSS",
            category: "news",
            engine: "rss",
            description: "BBC top-stories RSS",
            default_enabled: true,
            default_config: json!({"url":"https://feeds.bbci.co.uk/news/rss.xml"}),
        },
        ConnectorDef {
            id: "rss_npr",
            name: "NPR RSS",
            category: "news",
            engine: "rss",
            description: "NPR top-stories RSS",
            default_enabled: false,
            default_config: json!({"url":"https://feeds.npr.org/1001/rss.xml"}),
        },
        ConnectorDef {
            id: "rss_aljazeera",
            name: "Al Jazeera RSS",
            category: "news",
            engine: "rss",
            description: "Al Jazeera all-news RSS",
            default_enabled: false,
            default_config: json!({"url":"https://www.aljazeera.com/xml/rss/all.xml"}),
        },
        ConnectorDef {
            id: "rss_guardian",
            name: "The Guardian RSS",
            category: "news",
            engine: "rss",
            description: "Guardian world-news RSS",
            default_enabled: false,
            default_config: json!({"url":"https://www.theguardian.com/world/rss"}),
        },
        ConnectorDef {
            id: "rss_googlenews",
            name: "Google News RSS",
            category: "news",
            engine: "rss",
            description: "Google News search RSS; query configurable",
            default_enabled: false,
            default_config: json!({
                "url": "https://news.google.com/rss/search?q=technology&hl=en-US&gl=US&ceid=US:en"
            }),
        },
        ConnectorDef {
            id: "rss_youtube",
            name: "YouTube RSS",
            category: "video",
            engine: "rss",
            description: "YouTube channel RSS (Fireship default); url configurable",
            default_enabled: false,
            default_config: json!({
                "url": "https://www.youtube.com/feeds/videos.xml?channel_id=UCsBjURrPoezykLs9EqgamOA"
            }),
        },
        ConnectorDef {
            id: "custom_rss",
            name: "Custom RSS/Atom",
            category: "news",
            engine: "rss",
            description: "Any RSS/Atom URL you supply in config",
            default_enabled: false,
            default_config: json!({"url":"https://hnrss.org/frontpage"}),
        },
        ConnectorDef {
            id: "reddit",
            name: "Reddit (experimental)",
            category: "social/forum",
            engine: "reddit",
            description: "r/<sub> hot.json; upstream often 403 unauthenticated",
            default_enabled: false,
            default_config: json!({"subreddit":"rust"}),
        },
    ]
}

fn cfg_str(cfg: &Value, key: &str, def: &str) -> String {
    cfg.get(key)
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(def)
        .trim_end_matches('/')
        .to_string()
}

async fn get_json(client: &reqwest::Client, url: &str) -> Result<Value, String> {
    let resp = client.get(url).send().await.map_err(send_err)?;
    let status = resp.status();
    if !status.is_success() {
        return Err(format!("HTTP {status}"));
    }
    resp.json().await.map_err(|e| format!("json: {e}"))
}
async fn get_text(client: &reqwest::Client, url: &str) -> Result<String, String> {
    let resp = client.get(url).send().await.map_err(send_err)?;
    let status = resp.status();
    if !status.is_success() {
        return Err(format!("HTTP {status}"));
    }
    resp.text().await.map_err(|e| e.to_string())
}

fn send_err(e: reqwest::Error) -> String {
    let mut root = std::error::Error::source(&e);
    while let Some(next) = root.and_then(|r| r.source()) {
        root = Some(next);
    }
    match root {
        Some(r) => format!("{e}: {r}"),
        None => e.to_string(),
    }
}

/// Restricts a client to public http(s) destinations: hostnames must resolve to
/// public addresses, and literal-IP hosts (which skip DNS) and redirects are checked
/// per request.
pub fn public_only(builder: reqwest::ClientBuilder) -> reqwest::ClientBuilder {
    builder
        .dns_resolver(PublicResolver)
        // Proxy::custom is the only hook that sees every request URL, including the
        // first; blocked URLs are routed to a sentinel proxy that PublicResolver refuses.
        .proxy(reqwest::Proxy::custom(|url| {
            (!is_allowed_url(url)).then_some(BLOCKED_PROXY)
        }))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 10 {
                attempt.error("too many redirects")
            } else if is_allowed_url(attempt.url()) {
                attempt.follow()
            } else {
                attempt.error("redirect to non-public or non-http(s) url blocked")
            }
        }))
}

const BLOCKED_HOST: &str = "non-public-address.invalid";
const BLOCKED_PROXY: &str = "http://non-public-address.invalid";

fn is_allowed_url(url: &reqwest::Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    if !matches!(url.scheme(), "http" | "https") {
        return false;
    }
    match host.trim_start_matches('[').trim_end_matches(']').parse() {
        Ok(ip) => is_public_ip(ip),
        Err(_) => true,
    }
}

struct PublicResolver;

impl reqwest::dns::Resolve for PublicResolver {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let host = name.as_str().to_string();
        Box::pin(async move {
            if host == BLOCKED_HOST {
                return Err("blocked non-public address".into());
            }
            let addrs: Vec<_> = tokio::net::lookup_host((host.as_str(), 0))
                .await?
                .filter(|a| is_public_ip(a.ip()))
                .collect();
            if addrs.is_empty() {
                return Err(format!("{host} has no public address").into());
            }
            Ok(Box::new(addrs.into_iter()) as reqwest::dns::Addrs)
        })
    }
}

pub fn is_public_ip(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(v4) => is_public_v4(v4),
        std::net::IpAddr::V6(v6) => is_public_v6(v6),
    }
}

fn is_public_v4(ip: std::net::Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(a == 0
        || ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_documentation()
        || a >= 224
        || (a == 100 && (64..128).contains(&b))
        || (a == 192 && b == 0 && c == 0)
        || (a == 198 && (b == 18 || b == 19)))
}

fn is_public_v6(ip: std::net::Ipv6Addr) -> bool {
    if let Some(v4) = ip.to_ipv4_mapped() {
        return is_public_v4(v4);
    }
    let s = ip.segments();
    if s[..6] == [0x64, 0xff9b, 0, 0, 0, 0] {
        return is_public_v4(std::net::Ipv4Addr::from(u128::from(ip) as u32));
    }
    !(s[..6] == [0; 6]
        || s[0] & 0xff00 == 0xff00
        || s[0] & 0xfe00 == 0xfc00
        || s[0] & 0xffc0 == 0xfe80
        || s[0] & 0xffc0 == 0xfec0
        || (s[0] == 0x2001 && s[1] == 0x0db8))
}

pub async fn fetch_one(
    client: &reqwest::Client,
    def: &ConnectorDef,
    cfg: &Value,
    limit: usize,
) -> Result<Vec<ItemDraft>, String> {
    let url: String = match def.engine {
        "lemmy" => format!(
            "{}/api/v3/post/list?limit={limit}&type_=Local&sort=New",
            cfg_str(cfg, "instance", "https://lemmy.world")
        ),
        "hn" => {
            format!("https://hn.algolia.com/api/v1/search?tags=front_page&hitsPerPage={limit}")
        }
        "mastodon" => format!(
            "{}/api/v1/timelines/public?limit={limit}",
            cfg_str(cfg, "instance", "https://fosstodon.org")
        ),
        "bluesky" => format!(
            "https://api.bsky.app/xrpc/app.bsky.feed.searchPosts?q={}&limit={limit}",
            urlenc(&cfg_str(cfg, "query", "technology"))
        ),
        "lobsters" => "https://lobste.rs/hottest.json".into(),
        "devto" => format!("https://dev.to/api/articles?per_page={limit}"),
        "github" => format!(
            "https://api.github.com/search/repositories?q={}&sort=stars&order=desc&per_page={limit}",
            urlenc(&cfg_str(cfg, "query", "language:rust"))
        ),
        "stackexchange" => format!(
            "https://api.stackexchange.com/2.3/questions?order=desc&sort=activity&site=stackoverflow&pagesize={limit}"
        ),
        "wikipedia" => format!(
            "https://en.wikipedia.org/w/api.php?action=query&format=json&list=recentchanges&rclimit={limit}&rcprop=user|timestamp|title|ids"
        ),
        "arxiv" => format!(
            "https://export.arxiv.org/api/query?search_query=all:{}&start=0&max_results={limit}",
            urlenc(&cfg_str(cfg, "query", "rust"))
        ),
        "rss" => cfg_str(cfg, "url", ""),
        "discourse" => format!(
            "{}/latest.json?no_definitions=true",
            cfg_str(cfg, "instance", "https://meta.discourse.org")
        ),
        "openalex" => format!(
            "https://api.openalex.org/works?sort=publication_date:desc&per-page={limit}"
        ),
        "reddit" => {
            let sub = cfg_str(cfg, "subreddit", "rust");
            if !sub.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                return Err(format!("invalid subreddit {sub:?}"));
            }
            format!(
                "https://www.reddit.com/r/{}/hot.json?limit={limit}&raw_json=1",
                urlenc(&sub)
            )
        }
        other => return Err(format!("unknown engine {other}")),
    };
    if url.is_empty() {
        return Err("no url configured".into());
    }
    match def.engine {
        "lemmy" => Ok(parse_lemmy(&get_json(client, &url).await?, limit)),
        "hn" => Ok(parse_hn(&get_json(client, &url).await?, limit)),
        "mastodon" => Ok(parse_mastodon(&get_json(client, &url).await?, limit)),
        "bluesky" => Ok(parse_bluesky(&get_json(client, &url).await?, limit)),
        "lobsters" => Ok(parse_lobsters(&get_json(client, &url).await?, limit)),
        "devto" => Ok(parse_devto(&get_json(client, &url).await?, limit)),
        "github" => Ok(parse_github(&get_json(client, &url).await?, limit)),
        "stackexchange" => Ok(parse_stackexchange(&get_json(client, &url).await?, limit)),
        "wikipedia" => Ok(parse_wikipedia(&get_json(client, &url).await?, limit)),
        "arxiv" | "rss" => Ok(parse_feed_xml(&get_text(client, &url).await?, limit)),
        "discourse" => Ok(parse_discourse(
            &get_json(client, &url).await?,
            &cfg_str(cfg, "instance", "https://meta.discourse.org"),
            limit,
        )),
        "openalex" => Ok(parse_openalex(&get_json(client, &url).await?, limit)),
        "reddit" => Ok(parse_reddit(&get_json(client, &url).await?, limit)),
        _ => unreachable!(),
    }
}

fn urlenc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b':' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}
