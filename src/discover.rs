//! Feed autodiscovery: find `<link rel="alternate" type="application/rss+xml">`
//! (or atom) on a page, the way browsers and feed readers do.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedCandidate {
    pub url: String,
    pub title: Option<String>,
    /// `rss` or `atom`.
    pub kind: &'static str,
}

/// True when the body itself is a feed document rather than a web page.
pub fn is_feed_body(body: &str) -> bool {
    let head = body.trim_start();
    let head = head.strip_prefix("<?xml").map_or(head, |rest| {
        rest.find("?>").map_or(rest, |i| &rest[i + 2..])
    });
    let head = head.trim_start().to_lowercase();
    head.starts_with("<rss") || head.starts_with("<feed") || head.starts_with("<rdf")
}

pub fn feed_kind(body: &str) -> &'static str {
    if body.trim_start().to_lowercase().contains("<feed") {
        "atom"
    } else {
        "rss"
    }
}

/// Feed links declared by a page, resolved against the page URL.
pub fn parse_feed_links(html: &str, page_url: &str) -> Vec<FeedCandidate> {
    let Ok(base) = reqwest::Url::parse(page_url) else {
        return Vec::new();
    };
    let lower = html.to_lowercase();
    let mut out = Vec::new();
    let mut pos = 0;
    while let Some(start) = lower[pos..].find("<link") {
        let start = pos + start;
        let Some(end) = lower[start..].find('>') else {
            break;
        };
        let tag = &html[start..start + end];
        pos = start + end + 1;
        let attrs = parse_attrs(tag);
        let get = |k: &str| attrs.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
        let rel = get("rel").unwrap_or("");
        if !rel
            .split_whitespace()
            .any(|r| r.eq_ignore_ascii_case("alternate"))
        {
            continue;
        }
        let kind = match get("type").unwrap_or("").to_lowercase().as_str() {
            "application/rss+xml" => "rss",
            "application/atom+xml" => "atom",
            _ => continue,
        };
        let Some(href) = get("href").filter(|h| !h.is_empty()) else {
            continue;
        };
        let Ok(url) = base.join(href) else { continue };
        if !matches!(url.scheme(), "http" | "https") {
            continue;
        }
        out.push(FeedCandidate {
            url: url.to_string(),
            title: get("title").map(str::to_string),
            kind,
        });
    }
    out
}

/// Minimal attribute scan for one tag: `name="value"`, `name='value'`, or bare.
fn parse_attrs(tag: &str) -> Vec<(String, String)> {
    let bytes = tag.as_bytes();
    let mut attrs = Vec::new();
    let mut i = 5; // skip "<link"
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'/') {
            i += 1;
        }
        let name_start = i;
        while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-') {
            i += 1;
        }
        if name_start == i {
            break;
        }
        let name = tag[name_start..i].to_lowercase();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let mut value = String::new();
        if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let quote = bytes[i];
                i += 1;
                let value_start = i;
                while i < bytes.len() && bytes[i] != quote {
                    i += 1;
                }
                value = tag[value_start..i].to_string();
                i += 1;
            } else {
                let value_start = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                value = tag[value_start..i].to_string();
            }
        }
        attrs.push((name, decode_entities(&value)));
    }
    attrs
}

fn decode_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_rss_and_atom_links_resolved() {
        let html = r#"<html><head>
          <link rel="stylesheet" href="/s.css">
          <link rel="alternate" type="application/rss+xml" title="RSS" href="/feed.xml">
          <LINK HREF='https://x.example/a.atom' TYPE='application/atom+xml' REL='alternate'>
          <link rel="alternate" type="text/html" href="/other">
        </head></html>"#;
        let found = parse_feed_links(html, "https://blog.example/posts/1");
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].url, "https://blog.example/feed.xml");
        assert_eq!(found[0].title.as_deref(), Some("RSS"));
        assert_eq!(found[1].kind, "atom");
    }

    #[test]
    fn recognizes_feed_bodies() {
        assert!(is_feed_body("<?xml version=\"1.0\"?><rss><channel/></rss>"));
        assert!(is_feed_body(
            "<feed xmlns=\"http://www.w3.org/2005/Atom\"></feed>"
        ));
        assert!(!is_feed_body("<!doctype html><html></html>"));
    }
}
