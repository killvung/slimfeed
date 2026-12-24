mod registry;

use serde_json::Value;

use crate::db::{Db, DbResult, UserConnector};
pub use crate::net::FetchError;
use crate::net::{get_text, get_text_conditional, ConditionalText};
use crate::parsers::*;

pub use registry::all;

pub struct ConnectorDef {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub engine: Engine,
    pub description: &'static str,
    pub default_enabled: bool,
    pub default_config: Value,
    /// Settings the user may change. Drives API validation and the settings form.
    pub config_fields: &'static [ConfigField],
}

impl ConnectorDef {
    pub fn new(
        id: &'static str,
        name: &'static str,
        category: &'static str,
        engine: Engine,
        description: &'static str,
    ) -> Self {
        Self {
            id,
            name,
            category,
            engine,
            description,
            default_enabled: false,
            default_config: Value::Object(Default::default()),
            config_fields: &[],
        }
    }

    pub fn default_enabled(mut self) -> Self {
        self.default_enabled = true;
        self
    }

    pub fn config(mut self, default_config: Value) -> Self {
        self.default_config = default_config;
        self
    }

    pub fn fields(mut self, config_fields: &'static [ConfigField]) -> Self {
        self.config_fields = config_fields;
        self
    }
}

/// One user-editable connector setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConfigField {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: ConfigFieldKind,
    pub placeholder: &'static str,
    pub help: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigFieldKind {
    Text,
    Url,
    Query,
    Subreddit,
}

impl ConfigFieldKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Url => "url",
            Self::Query => "query",
            Self::Subreddit => "subreddit",
        }
    }
}

impl ConfigField {
    pub const fn url(key: &'static str, label: &'static str, placeholder: &'static str) -> Self {
        Self {
            key,
            label,
            kind: ConfigFieldKind::Url,
            placeholder,
            help: "",
        }
    }

    pub const fn query(key: &'static str, label: &'static str, placeholder: &'static str) -> Self {
        Self {
            key,
            label,
            kind: ConfigFieldKind::Query,
            placeholder,
            help: "",
        }
    }

    pub const fn subreddit() -> Self {
        Self {
            key: "subreddit",
            label: "Subreddit",
            kind: ConfigFieldKind::Subreddit,
            placeholder: "rust",
            help: "Name only, without r/.",
        }
    }
}

/// Checks a proposed config against the connector's declared fields.
/// Unknown keys, non-string values, and malformed values are rejected so a
/// typo cannot silently fall back to a default at fetch time.
pub fn validate_config(def: &ConnectorDef, config: &Value) -> Result<(), String> {
    let Some(obj) = config.as_object() else {
        return Err("config must be a JSON object".into());
    };
    for (key, value) in obj {
        let Some(field) = def.config_fields.iter().find(|f| f.key == key) else {
            let allowed: Vec<_> = def.config_fields.iter().map(|f| f.key).collect();
            return Err(if allowed.is_empty() {
                format!("{} has no settings", def.name)
            } else {
                format!("unknown setting {key:?}; allowed: {}", allowed.join(", "))
            });
        };
        let Some(text) = value.as_str() else {
            return Err(format!("{} must be text", field.label));
        };
        let text = text.trim();
        if text.is_empty() {
            return Err(format!("{} must not be empty", field.label));
        }
        match field.kind {
            ConfigFieldKind::Url => {
                if text.len() > 2000 {
                    return Err(format!("{} is too long", field.label));
                }
                let url = reqwest::Url::parse(text)
                    .map_err(|_| format!("{} must be a valid URL", field.label))?;
                if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
                    return Err(format!("{} must be an http(s) URL", field.label));
                }
            }
            ConfigFieldKind::Subreddit => {
                if text.len() > 50 || !text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                {
                    return Err("Subreddit must be letters, digits, or underscores".into());
                }
            }
            ConfigFieldKind::Text | ConfigFieldKind::Query => {
                if text.chars().count() > 200 {
                    return Err(format!("{} is too long (200 characters max)", field.label));
                }
            }
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    Lemmy,
    Hn,
    Mastodon,
    Bluesky,
    Lobsters,
    Devto,
    Github,
    StackExchange,
    Wikipedia,
    Arxiv,
    Rss,
    Discourse,
    OpenAlex,
    Reddit,
}

const DISCOURSE_DEFAULT: &str = "https://meta.discourse.org";

impl Engine {
    pub fn as_str(self) -> &'static str {
        match self {
            Engine::Lemmy => "lemmy",
            Engine::Hn => "hn",
            Engine::Mastodon => "mastodon",
            Engine::Bluesky => "bluesky",
            Engine::Lobsters => "lobsters",
            Engine::Devto => "devto",
            Engine::Github => "github",
            Engine::StackExchange => "stackexchange",
            Engine::Wikipedia => "wikipedia",
            Engine::Arxiv => "arxiv",
            Engine::Rss => "rss",
            Engine::Discourse => "discourse",
            Engine::OpenAlex => "openalex",
            Engine::Reddit => "reddit",
        }
    }

    pub fn url(self, cfg: &Value, limit: usize) -> Result<String, FetchError> {
        let url = match self {
            Engine::Lemmy => format!(
                "{}/api/v3/post/list?limit={limit}&type_=Local&sort=New",
                cfg_str(cfg, "instance", "https://lemmy.world")
            ),
            Engine::Hn => {
                format!("https://hn.algolia.com/api/v1/search?tags=front_page&hitsPerPage={limit}")
            }
            Engine::Mastodon => format!(
                "{}/api/v1/timelines/public?limit={limit}",
                cfg_str(cfg, "instance", "https://fosstodon.org")
            ),
            Engine::Bluesky => format!(
                "https://api.bsky.app/xrpc/app.bsky.feed.searchPosts?q={}&limit={limit}",
                urlenc(&cfg_str(cfg, "query", "technology"))
            ),
            Engine::Lobsters => "https://lobste.rs/hottest.json".into(),
            Engine::Devto => format!("https://dev.to/api/articles?per_page={limit}"),
            Engine::Github => format!(
                "https://api.github.com/search/repositories?q={}&sort=stars&order=desc&per_page={limit}",
                urlenc(&cfg_str(cfg, "query", "language:rust"))
            ),
            Engine::StackExchange => format!(
                "https://api.stackexchange.com/2.3/questions?order=desc&sort=activity&site=stackoverflow&pagesize={limit}"
            ),
            Engine::Wikipedia => format!(
                "https://en.wikipedia.org/w/api.php?action=query&format=json&list=recentchanges&rclimit={limit}&rcprop=user|timestamp|title|ids|comment"
            ),
            Engine::Arxiv => format!(
                "https://export.arxiv.org/api/query?search_query=all:{}&start=0&max_results={limit}",
                urlenc(&cfg_str(cfg, "query", "rust"))
            ),
            Engine::Rss => cfg_str(cfg, "url", ""),
            Engine::Discourse => format!(
                "{}/latest.json?no_definitions=true",
                cfg_str(cfg, "instance", DISCOURSE_DEFAULT)
            ),
            Engine::OpenAlex => format!(
                "https://api.openalex.org/works?sort=publication_date:desc&per-page={limit}"
            ),
            Engine::Reddit => {
                let sub = cfg_str(cfg, "subreddit", "rust");
                if !sub.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                    return Err(FetchError::InvalidConfig(format!(
                        "invalid subreddit {sub:?}"
                    )));
                }
                format!(
                    "https://www.reddit.com/r/{}/hot.json?limit={limit}&raw_json=1",
                    urlenc(&sub)
                )
            }
        };
        if url.is_empty() {
            return Err(FetchError::InvalidConfig("no url configured".into()));
        }
        Ok(url)
    }

    pub fn parse(
        self,
        body: &str,
        cfg: &Value,
        limit: usize,
    ) -> Result<Vec<ItemDraft>, FetchError> {
        let json = || serde_json::from_str::<Value>(body);
        Ok(match self {
            Engine::Lemmy => parse_lemmy(&json()?, limit),
            Engine::Hn => parse_hn(&json()?, limit),
            Engine::Mastodon => parse_mastodon(&json()?, limit),
            Engine::Bluesky => parse_bluesky(&json()?, limit),
            Engine::Lobsters => parse_lobsters(&json()?, limit),
            Engine::Devto => parse_devto(&json()?, limit),
            Engine::Github => parse_github(&json()?, limit),
            Engine::StackExchange => parse_stackexchange(&json()?, limit),
            Engine::Wikipedia => parse_wikipedia(&json()?, limit),
            Engine::Arxiv | Engine::Rss => parse_feed_xml(body, limit),
            Engine::Discourse => parse_discourse(
                &json()?,
                &cfg_str(cfg, "instance", DISCOURSE_DEFAULT),
                limit,
            ),
            Engine::OpenAlex => parse_openalex(&json()?, limit),
            Engine::Reddit => parse_reddit(&json()?, limit),
        })
    }
}

/// Adds rows for registry connectors the user doesn't have yet, using registry defaults.
pub fn seed_for_user(db: &Db, user_id: i64) -> DbResult<()> {
    let defaults: Vec<_> = all()
        .into_iter()
        .map(|d| (d.id, d.default_enabled, d.default_config.to_string()))
        .collect();
    db.seed_connectors(user_id, &defaults)
}

/// The user's connector rows, including any registry connectors added since they registered.
pub fn for_user(db: &Db, user_id: i64) -> DbResult<Vec<UserConnector>> {
    seed_for_user(db, user_id)?;
    db.user_connectors(user_id)
}

/// The registry definition a user row fetches with: its `instance_of` for
/// user-defined instances, else its own id.
pub fn def_for<'a>(defs: &'a [ConnectorDef], uc: &UserConnector) -> Option<&'a ConnectorDef> {
    let id = uc.instance_of.as_deref().unwrap_or(&uc.connector_id);
    defs.iter().find(|d| d.id == id)
}

/// A stable, readable id for a new instance: `<base>-<slug(name)>`, with a
/// numeric suffix when the user already has that id.
pub fn instance_id(base_id: &str, name: &str, existing: &[String]) -> String {
    let slug: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let slug = slug.trim_matches('-');
    let slug = if slug.is_empty() { "instance" } else { slug };
    let first = format!("{base_id}-{slug}");
    if !existing.contains(&first) {
        return first;
    }
    (2..)
        .map(|n| format!("{first}-{n}"))
        .find(|id| !existing.contains(id))
        .unwrap()
}

pub async fn fetch_one(
    client: &reqwest::Client,
    def: &ConnectorDef,
    cfg: &Value,
    limit: usize,
) -> Result<Vec<ItemDraft>, FetchError> {
    let url = def.engine.url(cfg, limit)?;
    let body = get_text(client, &url).await?;
    def.engine.parse(&body, cfg, limit)
}

/// One connector fetch with its conditional-request validators.
pub struct Fetched {
    pub items: Vec<ItemDraft>,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub not_modified: bool,
}

pub async fn fetch_one_conditional(
    client: &reqwest::Client,
    def: &ConnectorDef,
    cfg: &Value,
    limit: usize,
    etag: Option<&str>,
    last_modified: Option<&str>,
) -> Result<Fetched, FetchError> {
    let url = def.engine.url(cfg, limit)?;
    match get_text_conditional(client, &url, etag, last_modified).await? {
        ConditionalText::NotModified => Ok(Fetched {
            items: Vec::new(),
            etag: etag.map(str::to_string),
            last_modified: last_modified.map(str::to_string),
            not_modified: true,
        }),
        ConditionalText::Body {
            text,
            etag,
            last_modified,
        } => Ok(Fetched {
            items: def.engine.parse(&text, cfg, limit)?,
            etag,
            last_modified,
            not_modified: false,
        }),
    }
}

fn cfg_str(cfg: &Value, key: &str, def: &str) -> String {
    cfg.get(key)
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(def)
        .trim_end_matches('/')
        .to_string()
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn def(id: &str) -> ConnectorDef {
        all().into_iter().find(|d| d.id == id).unwrap()
    }

    #[test]
    fn every_default_config_validates() {
        for d in all() {
            assert_eq!(
                validate_config(&d, &d.default_config),
                Ok(()),
                "{} default config",
                d.id
            );
        }
    }

    #[test]
    fn unknown_and_mistyped_settings_are_rejected() {
        let rss = def("custom_rss");
        assert!(validate_config(&rss, &json!({"url": "https://x.example/f.xml"})).is_ok());
        assert!(validate_config(&rss, &json!({"urll": "https://x.example/f.xml"})).is_err());
        assert!(validate_config(&rss, &json!({"url": "not a url"})).is_err());
        assert!(validate_config(&rss, &json!({"url": "ftp://x.example/f.xml"})).is_err());
        assert!(validate_config(&rss, &json!({"url": 42})).is_err());
        assert!(validate_config(&rss, &json!({"url": "  "})).is_err());
        assert!(validate_config(&rss, &json!([1, 2])).is_err());
    }

    #[test]
    fn connectors_without_settings_reject_config() {
        let hn = def("hackernews");
        assert!(validate_config(&hn, &json!({})).is_ok());
        assert!(validate_config(&hn, &json!({"query": "rust"})).is_err());
    }

    #[test]
    fn subreddit_setting_is_validated() {
        let reddit = def("reddit");
        assert!(validate_config(&reddit, &json!({"subreddit": "rust"})).is_ok());
        assert!(validate_config(&reddit, &json!({"subreddit": "../etc"})).is_err());
        assert!(validate_config(&reddit, &json!({"subreddit": "r/rust"})).is_err());
    }
}
