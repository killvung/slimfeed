use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// Why a connector fetch failed, typed so callers can branch on it:
/// back off on 429, give up on 403, report a blocked address differently
/// from a network failure.
#[derive(Debug, thiserror::Error)]
pub enum FetchError {
    #[error("{0}")]
    InvalidConfig(String),
    #[error("HTTP {status}")]
    Http { status: u16 },
    #[error("timeout")]
    Timeout,
    #[error("response larger than {limit} bytes")]
    TooLarge { limit: usize },
    #[error("blocked: {0}")]
    Blocked(String),
    #[error("{0}")]
    Network(String),
    #[error("json: {0}")]
    Decode(#[from] serde_json::Error),
}

/// Largest upstream response body accepted. Feeds and API pages for 20 items
/// are far below this; anything bigger is a hostile or broken upstream and
/// must not be buffered whole on a small machine.
pub const MAX_BODY_BYTES: usize = 2 * 1024 * 1024;

/// A conditional GET outcome. Validators come from the previous response's
/// `ETag` / `Last-Modified` headers.
pub enum ConditionalText {
    NotModified,
    Body {
        text: String,
        etag: Option<String>,
        last_modified: Option<String>,
    },
}

pub async fn get_text(client: &reqwest::Client, url: &str) -> Result<String, FetchError> {
    match get_text_conditional(client, url, None, None).await? {
        ConditionalText::Body { text, .. } => Ok(text),
        // No validators were sent, so a 304 is a broken upstream.
        ConditionalText::NotModified => Err(FetchError::Http { status: 304 }),
    }
}

pub async fn get_text_conditional(
    client: &reqwest::Client,
    url: &str,
    etag: Option<&str>,
    last_modified: Option<&str>,
) -> Result<ConditionalText, FetchError> {
    let mut req = client.get(url);
    if let Some(etag) = etag {
        req = req.header(reqwest::header::IF_NONE_MATCH, etag);
    }
    if let Some(last_modified) = last_modified {
        req = req.header(reqwest::header::IF_MODIFIED_SINCE, last_modified);
    }
    let mut resp = req.send().await.map_err(send_err)?;
    let status = resp.status();
    if status == reqwest::StatusCode::NOT_MODIFIED {
        return Ok(ConditionalText::NotModified);
    }
    if !status.is_success() {
        return Err(FetchError::Http {
            status: status.as_u16(),
        });
    }
    if resp
        .content_length()
        .is_some_and(|n| n > MAX_BODY_BYTES as u64)
    {
        return Err(FetchError::TooLarge {
            limit: MAX_BODY_BYTES,
        });
    }
    let mut body: Vec<u8> = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(send_err)? {
        if body.len() + chunk.len() > MAX_BODY_BYTES {
            return Err(FetchError::TooLarge {
                limit: MAX_BODY_BYTES,
            });
        }
        body.extend_from_slice(&chunk);
    }
    let header = |name: reqwest::header::HeaderName| {
        resp.headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string)
    };
    let etag = header(reqwest::header::ETAG);
    let last_modified = header(reqwest::header::LAST_MODIFIED);
    Ok(ConditionalText::Body {
        text: String::from_utf8_lossy(&body).into_owned(),
        etag,
        last_modified,
    })
}

fn send_err(e: reqwest::Error) -> FetchError {
    if e.is_timeout() {
        return FetchError::Timeout;
    }
    let mut root = std::error::Error::source(&e);
    while let Some(next) = root.and_then(|r| r.source()) {
        root = Some(next);
    }
    let message = match root {
        Some(r) => format!("{e}: {r}"),
        None => e.to_string(),
    };
    // The SSRF guard reports through the resolver and redirect policy; those
    // messages are ours, so matching them is reliable.
    if message.contains("blocked non-public address")
        || message.contains("has no public address")
        || message.contains("non-public or non-http(s) url blocked")
    {
        FetchError::Blocked(message)
    } else {
        FetchError::Network(message)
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

pub fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_public_v4(v4),
        IpAddr::V6(v6) => is_public_v6(v6),
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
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

fn is_public_v6(ip: Ipv6Addr) -> bool {
    if let Some(v4) = ip.to_ipv4_mapped() {
        return is_public_v4(v4);
    }
    let s = ip.segments();
    if s[..6] == [0x64, 0xff9b, 0, 0, 0, 0] {
        return is_public_v4(Ipv4Addr::from(u128::from(ip) as u32));
    }
    !(s[..6] == [0; 6]
        || s[0] & 0xff00 == 0xff00
        || s[0] & 0xfe00 == 0xfc00
        || s[0] & 0xffc0 == 0xfe80
        || s[0] & 0xffc0 == 0xfec0
        || (s[0] == 0x2001 && s[1] == 0x0db8))
}
