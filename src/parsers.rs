use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub struct ItemDraft {
    pub external_id: String,
    pub title: String,
    pub url: String,
    pub author: Option<String>,
    pub body: Option<String>,
    pub published_at: Option<String>,
    pub score: Option<i64>,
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
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn draft(id: String, title: String, url: String) -> ItemDraft {
    ItemDraft {
        external_id: id,
        title,
        url,
        author: None,
        body: None,
        published_at: None,
        score: None,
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
            d.body = nonempty(s(post, "body"));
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
            d.published_at = nonempty(s(p, "created_at"));
            d.score = i(p, "favourites_count");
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
                s(p, "url").unwrap_or_default(),
            );
            d.author = nonempty(s(p, "submitter"));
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
            d.body = nonempty(s(p, "description"));
            d.published_at = nonempty(s(p, "published_at"));
            d.score = i(p, "positive_reactions_count");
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
            d.body = nonempty(s(p, "description"));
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
                Some(t) => t,
                None => continue,
            };
            let mut d = draft(
                i(p, "question_id")
                    .map(|n| n.to_string())
                    .unwrap_or_default(),
                title,
                s(p, "link").unwrap_or_default(),
            );
            d.author = p.get("owner").and_then(|o| nonempty(s(o, "display_name")));
            d.score = i(p, "score");
            if let Some(ts) = i(p, "creation_date") {
                d.published_at = Some(ts.to_string());
            }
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
            let revid = i(p, "revid").map(|n| n.to_string()).unwrap_or_default();
            let mut d = draft(
                revid.clone(),
                title.clone(),
                format!("https://en.wikipedia.org/wiki/{}", title.replace(' ', "_")),
            );
            d.author = nonempty(s(p, "user"));
            if let Some(ts) = i(p, "timestamp") {
                d.published_at = Some(ts.to_string());
            }
            out.push(d);
        }
    }
    out
}

pub fn parse_discourse(v: &Value, limit: usize) -> Vec<ItemDraft> {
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
                format!(
                    "https://meta.discourse.org/t/{slug}/{}",
                    i(p, "id").unwrap_or(0)
                ),
            );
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
        date: String,
    }
    let mut reader = Reader::from_str(xml);
    let mut out: Vec<ItemDraft> = vec![];
    let mut cur: Option<F> = None;
    let mut tag = String::new();
    let mut buf = String::new();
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
                tag = name;
                buf.clear();
            }
            Ok(Event::Empty(e)) => {
                let name = local(&String::from_utf8_lossy(e.name().as_ref()));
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
            Ok(Event::Text(e)) => {
                buf.push_str(&e.unescape().unwrap_or_default());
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
                        "description" | "summary" | "content" if f.body.is_empty() => {
                            f.body = strip_html(&txt)
                        }
                        "author" | "name" | "dc:creator" | "creator" if f.author.is_empty() => {
                            f.author = strip_html(&txt)
                        }
                        "pubDate" | "published" | "updated" | "date" if f.date.is_empty() => {
                            f.date = txt
                        }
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
                                published_at: nonempty(Some(f.date)),
                                score: None,
                            });
                        }
                    }
                }
                let _ = &tag;
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
    }
    out
}
