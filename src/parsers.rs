use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub struct ItemDraft {
    pub external_id: String,
    pub title: String,
    pub url: String,
    pub author: Option<String>,
    pub body: Option<String>,
    /// Short summary supplied by the source; `None` when it has none, never derived from `body`.
    pub description: Option<String>,
    pub published_at: Option<String>,
    pub score: Option<i64>,
    /// Where the discussion lives when it differs from `url` (HN item page,
    /// Lemmy post, RSS comments link).
    pub discussion_url: Option<String>,
    pub thumbnail_url: Option<String>,
}

fn s(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(|x| x.as_str()).map(|x| x.to_string())
}
fn i(v: &Value, key: &str) -> Option<i64> {
    v.get(key)
        .and_then(|x| x.as_i64().or_else(|| x.as_u64().map(|u| u as i64)))
}
fn nonempty(x: Option<String>) -> Option<String> {
    x.filter(|t| !t.trim().is_empty())
}
fn epoch_to_rfc3339(ts: i64) -> Option<String> {
    chrono::DateTime::from_timestamp(ts, 0).map(|d| d.to_rfc3339())
}

/// Parses a source date string to epoch seconds. Sources send RFC 3339
/// (Atom, most JSON APIs), RFC 2822 (RSS pubDate), plain dates (OpenAlex),
/// and occasionally a bare epoch. Anything else is `None`, never a guess.
pub fn parse_published_at(text: &str) -> Option<i64> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(text) {
        return Some(dt.timestamp());
    }
    if let Ok(dt) = chrono::DateTime::parse_from_rfc2822(text) {
        return Some(dt.timestamp());
    }
    if let Ok(date) = chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d") {
        return date.and_hms_opt(0, 0, 0).map(|dt| dt.and_utc().timestamp());
    }
    if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S") {
        return Some(dt.and_utc().timestamp());
    }
    // Bare epoch seconds, bounded to a plausible publication window.
    text.parse::<i64>()
        .ok()
        .filter(|ts| (0..=4_102_444_800).contains(ts))
}

fn named_entity(name: &str) -> Option<&'static str> {
    Some(match name {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        "nbsp" => " ",
        "hellip" => "…",
        "mdash" => "—",
        "ndash" => "–",
        "lsquo" => "‘",
        "rsquo" => "’",
        "ldquo" => "“",
        "rdquo" => "”",
        "laquo" => "«",
        "raquo" => "»",
        "bull" => "•",
        "middot" => "·",
        "eacute" => "é",
        "egrave" => "è",
        "aacute" => "á",
        "agrave" => "à",
        "iacute" => "í",
        "oacute" => "ó",
        "uacute" => "ú",
        "ntilde" => "ñ",
        "ccedil" => "ç",
        "auml" => "ä",
        "ouml" => "ö",
        "uuml" => "ü",
        "szlig" => "ß",
        "copy" => "©",
        "reg" => "®",
        "trade" => "™",
        "deg" => "°",
        "euro" => "€",
        "pound" => "£",
        "times" => "×",
        _ => return None,
    })
}

/// Decodes HTML named and numeric character references; unknown ones are left as-is.
pub fn decode_entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        // Only scan the entity window: a ';' further than 32 chars of name
        // cannot be an entity, and scanning to end-of-string per bare '&'
        // is quadratic on hostile feed text.
        let window = &rest.as_bytes()[1..rest.len().min(34)];
        let decoded = window.iter().position(|&b| b == b';').and_then(|end| {
            let name = &rest[1..=end];
            let ch = match name.strip_prefix('#') {
                Some(num) => {
                    let n = match num.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok(),
                        None => num.parse().ok(),
                    };
                    n.and_then(char::from_u32).map(String::from)
                }
                None => named_entity(name).map(String::from),
            };
            ch.map(|c| (c, end + 2))
        });
        match decoded {
            Some((c, len)) => {
                out.push_str(&c);
                rest = &rest[len..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

pub fn strip_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_tag = false;
    for ch in text.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    decode_entities(&out)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn draft(id: String, title: String, url: String) -> ItemDraft {
    ItemDraft {
        external_id: id,
        title,
        url,
        author: None,
        body: None,
        description: None,
        published_at: None,
        score: None,
        discussion_url: None,
        thumbnail_url: None,
    }
}

pub fn parse_hn(v: &Value, limit: usize) -> Vec<ItemDraft> {
    let mut out = vec![];
    if let Some(hits) = v.get("hits").and_then(|x| x.as_array()) {
        for h in hits {
            if out.len() >= limit {
                break;
            }
            let title = match nonempty(s(h, "title")) {
                Some(t) => t,
                None => continue,
            };
            let mut d = draft(
                s(h, "objectID").unwrap_or_default(),
                title,
                s(h, "url")
                    .or_else(|| s(h, "story_url"))
                    .unwrap_or_default(),
            );
            d.author = nonempty(s(h, "author"));
            if !d.external_id.is_empty() {
                d.discussion_url = Some(format!(
                    "https://news.ycombinator.com/item?id={}",
                    d.external_id
                ));
            }
            d.published_at = nonempty(s(h, "created_at"));
            d.score = i(h, "points");
            if d.external_id.is_empty() {
                d.external_id = d.url.clone();
            }
            out.push(d);
        }
    }
    out
}

pub fn parse_lemmy(v: &Value, limit: usize) -> Vec<ItemDraft> {
    let mut out = vec![];
    if let Some(posts) = v.get("posts").and_then(|x| x.as_array()) {
        for p in posts {
            if out.len() >= limit {
                break;
            }
            let post = &p["post"];
            let title = match nonempty(s(post, "name")) {
                Some(t) => t,
                None => continue,
            };
            let mut d = draft(
                i(post, "id").map(|n| n.to_string()).unwrap_or_default(),
                title,
                s(post, "url")
                    .or_else(|| s(post, "ap_id"))
                    .unwrap_or_default(),
            );
            d.discussion_url = nonempty(s(post, "ap_id")).filter(|u| *u != d.url);
            d.thumbnail_url = nonempty(s(post, "thumbnail_url"));
            d.body = nonempty(s(post, "body"));
            d.description = nonempty(s(post, "embed_description"));
            d.published_at = nonempty(s(post, "published"));
            d.score = i(post, "score");
            d.author = p.get("creator").and_then(|c| nonempty(s(c, "name")));
            out.push(d);
        }
    }
    out
}

pub fn parse_mastodon(v: &Value, limit: usize) -> Vec<ItemDraft> {
    let mut out = vec![];
    if let Some(arr) = v.as_array() {
        for p in arr {
            if out.len() >= limit {
                break;
            }
            let author = p.get("account").and_then(|a| nonempty(s(a, "username")));
            let text = strip_html(&s(p, "content").unwrap_or_default());
            if text.is_empty() {
                continue;
            }
            let title = match &author {
                Some(a) => format!("{a}: {}", truncate(&text, 120)),
                None => truncate(&text, 120),
            };
            let mut d = draft(
                s(p, "id").unwrap_or_default(),
                title,
                s(p, "uri").unwrap_or_default(),
            );
            d.author = author;
            d.body = Some(text);
            d.description = p
                .get("card")
                .and_then(|c| s(c, "description"))
                .map(|t| strip_html(&t))
                .filter(|t| !t.is_empty());
            d.published_at = nonempty(s(p, "created_at"));
            d.score = i(p, "favourites_count");
            d.thumbnail_url = p
                .pointer("/media_attachments/0/preview_url")
                .and_then(|x| x.as_str())
                .map(String::from);
            out.push(d);
        }
    }
    out
}

pub fn parse_bluesky(v: &Value, limit: usize) -> Vec<ItemDraft> {
    let mut out = vec![];
    if let Some(posts) = v.get("posts").and_then(|x| x.as_array()) {
        for p in posts {
            if out.len() >= limit {
                break;
            }
            let rec = match p.get("record") {
                Some(r) => r,
                None => continue,
            };
            let text = match nonempty(s(rec, "text")) {
                Some(t) => t,
                None => continue,
            };
            let author = p.get("author").and_then(|a| nonempty(s(a, "handle")));
            let mut d = draft(
                s(p, "uri").unwrap_or_default(),
                truncate(&text, 120),
                format!(
                    "https://bsky.app/profile/{}/post/{}",
                    author.clone().unwrap_or_default(),
                    s(p, "uri")
                        .unwrap_or_default()
                        .rsplit('/')
                        .next()
                        .unwrap_or("")
                ),
            );
            d.author = author;
            d.body = Some(text);
            d.description = nonempty(
                p.pointer("/embed/external/description")
                    .or_else(|| rec.pointer("/embed/external/description"))
                    .and_then(|x| x.as_str())
                    .map(String::from),
            );
            d.published_at = nonempty(s(rec, "createdAt"));
            if let Some(like) = p.get("likeCount").and_then(|x| x.as_i64()) {
                d.score = Some(like);
            }
            out.push(d);
        }
    }
    out
}

pub fn parse_lobsters(v: &Value, limit: usize) -> Vec<ItemDraft> {
    let mut out = vec![];
    if let Some(arr) = v.as_array() {
        for p in arr {
            if out.len() >= limit {
                break;
            }
            let title = match nonempty(s(p, "title")) {
                Some(t) => t,
                None => continue,
            };
            let mut d = draft(
                s(p, "short_id").unwrap_or_default(),
                title,
                nonempty(s(p, "url"))
                    .or_else(|| nonempty(s(p, "comments_url")))
                    .or_else(|| s(p, "short_id_url"))
                    .unwrap_or_default(),
            );
            d.author = nonempty(s(p, "submitter"));
            d.discussion_url = nonempty(s(p, "comments_url")).filter(|u| *u != d.url);
            d.description = nonempty(s(p, "description_plain"));
            d.published_at = nonempty(s(p, "created_at"));
            d.score = i(p, "score");
            out.push(d);
        }
    }
    out
}

pub fn parse_devto(v: &Value, limit: usize) -> Vec<ItemDraft> {
    let mut out = vec![];
    if let Some(arr) = v.as_array() {
        for p in arr {
            if out.len() >= limit {
                break;
            }
            let title = match nonempty(s(p, "title")) {
                Some(t) => t,
                None => continue,
            };
            let mut d = draft(
                i(p, "id").map(|n| n.to_string()).unwrap_or_default(),
                title,
                s(p, "url").unwrap_or_default(),
            );
            d.author = p.get("user").and_then(|u| nonempty(s(u, "username")));
            d.description = nonempty(s(p, "description"));
            d.published_at = nonempty(s(p, "published_at"));
            d.score = i(p, "positive_reactions_count");
            d.thumbnail_url = nonempty(s(p, "cover_image"));
            out.push(d);
        }
    }
    out
}

pub fn parse_github(v: &Value, limit: usize) -> Vec<ItemDraft> {
    let mut out = vec![];
    if let Some(items) = v.get("items").and_then(|x| x.as_array()) {
        for p in items {
            if out.len() >= limit {
                break;
            }
            let title = match nonempty(s(p, "full_name")) {
                Some(t) => t,
                None => continue,
            };
            let mut d = draft(
                i(p, "id").map(|n| n.to_string()).unwrap_or_default(),
                title,
                s(p, "html_url").unwrap_or_default(),
            );
            d.description = nonempty(s(p, "description"));
            d.published_at = nonempty(s(p, "created_at"));
            d.score = i(p, "stargazers_count");
            d.author = p.get("owner").and_then(|o| nonempty(s(o, "login")));
            out.push(d);
        }
    }
    out
}

pub fn parse_stackexchange(v: &Value, limit: usize) -> Vec<ItemDraft> {
    let mut out = vec![];
    if let Some(items) = v.get("items").and_then(|x| x.as_array()) {
        for p in items {
            if out.len() >= limit {
                break;
            }
            let title = match nonempty(s(p, "title")) {
                Some(t) => decode_entities(&t),
                None => continue,
            };
            let mut d = draft(
                i(p, "question_id")
                    .map(|n| n.to_string())
                    .unwrap_or_default(),
                title,
                s(p, "link").unwrap_or_default(),
            );
            d.author = p
                .get("owner")
                .and_then(|o| nonempty(s(o, "display_name")))
                .map(|a| decode_entities(&a));
            d.score = i(p, "score");
            d.published_at = i(p, "creation_date").and_then(epoch_to_rfc3339);
            out.push(d);
        }
    }
    out
}

pub fn parse_wikipedia(v: &Value, limit: usize) -> Vec<ItemDraft> {
    let mut out = vec![];
    if let Some(rc) = v.pointer("/query/recentchanges").and_then(|x| x.as_array()) {
        for p in rc {
            if out.len() >= limit {
                break;
            }
            let title = match nonempty(s(p, "title")) {
                Some(t) => t,
                None => continue,
            };
            // Log entries all have revid 0; rcid is unique per change.
            let id = i(p, "rcid")
                .or_else(|| i(p, "revid"))
                .map(|n| n.to_string())
                .unwrap_or_default();
            let url = format!("https://en.wikipedia.org/wiki/{}", wiki_title_enc(&title));
            let mut d = draft(id, title, url);
            d.author = nonempty(s(p, "user"));
            d.description = nonempty(s(p, "comment"));
            d.published_at = match p.get("timestamp") {
                Some(Value::String(t)) => nonempty(Some(t.clone())),
                Some(t) => t.as_i64().and_then(epoch_to_rfc3339),
                None => None,
            };
            out.push(d);
        }
    }
    out
}

fn wiki_title_enc(title: &str) -> String {
    let mut out = String::with_capacity(title.len());
    for b in title.bytes() {
        match b {
            b' ' => out.push('_'),
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'_'
            | b'.'
            | b'~'
            | b':'
            | b'/'
            | b'('
            | b')'
            | b',' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub fn parse_discourse(v: &Value, base: &str, limit: usize) -> Vec<ItemDraft> {
    let base = base.trim_end_matches('/');
    let mut out = vec![];
    if let Some(topics) = v.pointer("/topic_list/topics").and_then(|x| x.as_array()) {
        for p in topics {
            if out.len() >= limit {
                break;
            }
            let title = match nonempty(s(p, "title")) {
                Some(t) => t,
                None => continue,
            };
            let slug = s(p, "slug").unwrap_or_default();
            let mut d = draft(
                i(p, "id").map(|n| n.to_string()).unwrap_or_default(),
                title,
                format!("{base}/t/{slug}/{}", i(p, "id").unwrap_or(0)),
            );
            d.description = nonempty(s(p, "excerpt").map(|t| decode_entities(&t)));
            d.published_at = nonempty(s(p, "created_at"));
            d.score = i(p, "posts_count");
            out.push(d);
        }
    }
    out
}

pub fn parse_openalex(v: &Value, limit: usize) -> Vec<ItemDraft> {
    let mut out = vec![];
    if let Some(items) = v.get("results").and_then(|x| x.as_array()) {
        for p in items {
            if out.len() >= limit {
                break;
            }
            let title = match nonempty(s(p, "title").or_else(|| s(p, "display_name"))) {
                Some(t) => t,
                None => continue,
            };
            let url = s(p, "doi")
                .map(|d| {
                    format!(
                        "https://doi.org/{}",
                        d.trim_start_matches("https://doi.org/")
                    )
                })
                .or_else(|| s(p, "id"))
                .unwrap_or_default();
            let mut d = draft(s(p, "id").unwrap_or_default(), title, url);
            d.published_at = nonempty(s(p, "publication_date"));
            d.score = i(p, "cited_by_count");
            out.push(d);
        }
    }
    out
}

pub fn parse_reddit(v: &Value, limit: usize) -> Vec<ItemDraft> {
    let mut out = vec![];
    if let Some(children) = v.pointer("/data/children").and_then(|x| x.as_array()) {
        for c in children {
            if out.len() >= limit {
                break;
            }
            let p = &c["data"];
            let title = match nonempty(s(p, "title")) {
                Some(t) => t,
                None => continue,
            };
            let mut d = draft(
                s(p, "id").unwrap_or_default(),
                title,
                s(p, "url").unwrap_or_default(),
            );
            d.author = nonempty(s(p, "author"));
            d.body = nonempty(s(p, "selftext"));
            d.score = i(p, "score");
            d.thumbnail_url = nonempty(s(p, "thumbnail")).filter(|u| u.starts_with("http"));
            d.discussion_url =
                nonempty(s(p, "permalink")).map(|path| format!("https://www.reddit.com{path}"));
            out.push(d);
        }
    }
    out
}

fn truncate(text: &str, n: usize) -> String {
    if text.chars().count() <= n {
        text.to_string()
    } else {
        format!("{}…", text.chars().take(n).collect::<String>())
    }
}

/// Generic RSS 2.0 / Atom / arXiv parser.
pub fn parse_feed_xml(xml: &str, limit: usize) -> Vec<ItemDraft> {
    use quick_xml::events::Event;
    use quick_xml::Reader;
    #[derive(Default)]
    struct F {
        id: String,
        title: String,
        link: String,
        author: String,
        body: String,
        description: String,
        date: String,
        comments: String,
        thumbnail: String,
    }
    let mut reader = Reader::from_str(xml);
    reader.config_mut().check_end_names = false;
    // Feeds in the wild carry bare ampersands ("AT&T"); keep them as text
    // instead of erroring, as quick-xml 0.36 did.
    reader.config_mut().allow_dangling_amp = true;
    let mut out: Vec<ItemDraft> = vec![];
    let mut cur: Option<F> = None;
    let mut buf = String::new();
    let mut last_err_pos = None;
    let local = |t: &str| t.rsplit(':').next().unwrap_or(t).to_string();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = local(&String::from_utf8_lossy(e.name().as_ref()));
                if name == "item" || name == "entry" {
                    cur = Some(F::default());
                }
                if name == "link" {
                    for a in e.attributes().flatten() {
                        if a.key.as_ref() == b"href" {
                            let h = String::from_utf8_lossy(&a.value).to_string();
                            if let Some(f) = cur.as_mut() {
                                if f.link.is_empty() {
                                    f.link = h;
                                }
                            }
                        }
                    }
                }
                if name == "thumbnail" || name == "enclosure" {
                    for a in e.attributes().flatten() {
                        if a.key.as_ref() == b"url" {
                            if let Some(f) = cur.as_mut() {
                                if f.thumbnail.is_empty() {
                                    f.thumbnail = String::from_utf8_lossy(&a.value).to_string();
                                }
                            }
                        }
                    }
                }
                buf.clear();
            }
            Ok(Event::Empty(e)) => {
                let name = local(&String::from_utf8_lossy(e.name().as_ref()));
                if name == "thumbnail" || name == "enclosure" {
                    for a in e.attributes().flatten() {
                        if a.key.as_ref() == b"url" {
                            if let Some(f) = cur.as_mut() {
                                if f.thumbnail.is_empty() {
                                    f.thumbnail = String::from_utf8_lossy(&a.value).to_string();
                                }
                            }
                        }
                    }
                }
                if name == "link" {
                    for a in e.attributes().flatten() {
                        if a.key.as_ref() == b"href" {
                            let h = String::from_utf8_lossy(&a.value).to_string();
                            if let Some(f) = cur.as_mut() {
                                if f.link.is_empty() {
                                    f.link = h;
                                }
                            }
                        }
                    }
                }
                buf.clear();
            }
            // Raw text is decoded leniently: feeds often use HTML entities XML doesn't define.
            Ok(Event::Text(e)) => {
                buf.push_str(&decode_entities(&String::from_utf8_lossy(&e)));
            }
            // quick-xml 0.41 splits entity references out of text events;
            // decode through the same bounded table as raw text.
            Ok(Event::GeneralRef(e)) => {
                let name = String::from_utf8_lossy(&e);
                buf.push_str(&decode_entities(&format!("&{name};")));
            }
            Ok(Event::CData(e)) => {
                buf.push_str(&String::from_utf8_lossy(&e));
            }
            Ok(Event::End(e)) => {
                let name = local(&String::from_utf8_lossy(e.name().as_ref()));
                if let Some(f) = cur.as_mut() {
                    let txt = buf.trim().to_string();
                    match name.as_str() {
                        "title" if f.title.is_empty() => f.title = txt,
                        "guid" | "id" if f.id.is_empty() => f.id = txt,
                        "link" if f.link.is_empty() || txt.starts_with("http") => {
                            if !txt.is_empty() {
                                f.link = txt;
                            }
                        }
                        "description" | "summary" if f.description.is_empty() => {
                            f.description = strip_html(&txt)
                        }
                        "content" | "encoded" if f.body.is_empty() => f.body = strip_html(&txt),
                        "author" | "name" | "creator" if f.author.is_empty() => {
                            f.author = strip_html(&txt)
                        }
                        "pubDate" | "published" | "updated" | "date" if f.date.is_empty() => {
                            f.date = txt
                        }
                        "comments" if f.comments.is_empty() => f.comments = txt,
                        _ => {}
                    }
                }
                if name == "item" || name == "entry" {
                    if let Some(f) = cur.take() {
                        if !f.title.is_empty() && out.len() < limit {
                            let id = if !f.id.is_empty() {
                                f.id
                            } else if !f.link.is_empty() {
                                f.link.clone()
                            } else {
                                f.title.clone()
                            };
                            out.push(ItemDraft {
                                external_id: id,
                                title: f.title,
                                url: f.link,
                                author: nonempty(Some(f.author)),
                                body: nonempty(Some(f.body)),
                                description: nonempty(Some(f.description)),
                                published_at: nonempty(Some(f.date)),
                                score: None,
                                discussion_url: nonempty(Some(f.comments)),
                                thumbnail_url: nonempty(Some(f.thumbnail)),
                            });
                        }
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => {
                let pos = reader.buffer_position();
                if last_err_pos == Some(pos) {
                    break;
                }
                last_err_pos = Some(pos);
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod published_at_tests {
    use super::parse_published_at;

    #[test]
    fn parses_source_date_formats() {
        // 2026-12-01T10:00:00Z
        assert_eq!(
            parse_published_at("2026-12-01T10:00:00Z"),
            Some(1_796_119_200)
        );
        assert_eq!(
            parse_published_at("2026-12-01T12:00:00+02:00"),
            Some(1_796_119_200)
        );
        assert_eq!(
            parse_published_at("Tue, 01 Dec 2026 10:00:00 GMT"),
            Some(1_796_119_200)
        );
        assert_eq!(parse_published_at("2026-12-01"), Some(1_796_083_200));
        assert_eq!(
            parse_published_at("2026-12-01 10:00:00"),
            Some(1_796_119_200)
        );
        assert_eq!(parse_published_at("1796119200"), Some(1_796_119_200));
    }

    #[test]
    fn rejects_garbage() {
        for text in ["", "  ", "yesterday", "2026-13-40", "-5", "99999999999999"] {
            assert_eq!(parse_published_at(text), None, "{text:?}");
        }
    }
}
