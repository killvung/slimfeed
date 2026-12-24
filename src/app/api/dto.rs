//! JSON shapes of the `/api` contract. Schema changes must be followed by regenerating
//! `frontend/openapi.json` (`tests/openapi.rs` fails otherwise).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::{IntoParams, ToSchema};

use crate::connectors::ConfigField;
use crate::db::ItemRow;
use crate::fetcher::FetchReport;

#[derive(Debug, Serialize, ToSchema)]
pub struct ErrorBody {
    pub error: String,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct Credentials {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Me {
    pub username: String,
}

/// One user-editable connector setting, as declared by the connector.
/// The settings form is rendered from these; patches are validated against them.
#[derive(Debug, Serialize, ToSchema)]
pub struct ConnectorConfigField {
    pub key: String,
    pub label: String,
    /// One of `text`, `url`, `query`, `subreddit`.
    pub kind: String,
    pub placeholder: String,
    pub help: String,
}

impl From<&ConfigField> for ConnectorConfigField {
    fn from(f: &ConfigField) -> Self {
        Self {
            key: f.key.to_string(),
            label: f.label.to_string(),
            kind: f.kind.as_str().to_string(),
            placeholder: f.placeholder.to_string(),
            help: f.help.to_string(),
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Connector {
    pub connector_id: String,
    pub name: String,
    pub category: String,
    pub engine: String,
    pub description: String,
    pub enabled: bool,
    #[schema(value_type = Object)]
    pub config: Value,
    pub config_fields: Vec<ConnectorConfigField>,
    /// Registry connector this is a user-defined instance of; `null` for
    /// built-in connectors.
    #[schema(required = true)]
    pub instance_of: Option<String>,
    /// Last fetch attempt, epoch seconds.
    #[schema(required = true)]
    pub last_fetch_at: Option<i64>,
    /// Last successful fetch (including 304), epoch seconds.
    #[schema(required = true)]
    pub last_success_at: Option<i64>,
    /// Why the last fetch failed; `null` after a success.
    #[schema(required = true)]
    pub last_error: Option<String>,
    pub consecutive_failures: i64,
}

/// Creates a user-defined instance of a registry connector.
#[derive(Debug, Deserialize, ToSchema)]
pub struct ConnectorCreate {
    /// Registry connector to instance, e.g. `custom_rss`.
    pub connector_id: String,
    pub name: String,
    #[schema(value_type = Object)]
    pub config: Value,
}

/// Fields left out are unchanged.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct ConnectorPatch {
    pub enabled: Option<bool>,
    /// Rename a user-defined instance.
    pub name: Option<String>,
    #[schema(value_type = Option<Object>)]
    pub config: Option<Value>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct OpmlImport {
    pub opml: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct OpmlImportResult {
    pub created: usize,
    /// Already subscribed; left untouched.
    pub skipped: usize,
    /// Outlines whose URL was not a valid http(s) feed URL.
    pub invalid: usize,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DiscoverRequest {
    pub url: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FeedCandidate {
    pub url: String,
    #[schema(required = true)]
    pub title: Option<String>,
    /// `rss` or `atom`.
    pub kind: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DiscoverResult {
    pub candidates: Vec<FeedCandidate>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PreviewItem {
    pub title: String,
    #[schema(required = true)]
    pub url: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PreviewResult {
    pub items: Vec<PreviewItem>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RuleCreate {
    pub pattern: String,
    /// Only `hide` for now.
    pub action: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Rule {
    pub id: i64,
    pub pattern: String,
    pub action: String,
}

impl From<crate::db::Rule> for Rule {
    fn from(r: crate::db::Rule) -> Self {
        Self {
            id: r.id,
            pattern: r.pattern,
            action: r.action,
        }
    }
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct DigestQuery {
    /// Look-back window in hours. Defaults to 24.
    pub hours: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Digest {
    pub generated_at: i64,
    pub items: Vec<FeedItem>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ApiToken {
    /// Shown once; only its hash is stored. Rotating invalidates the old one.
    pub token: String,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct FeedXmlQuery {
    pub token: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FeedItem {
    pub source_id: String,
    pub external_id: String,
    pub title: String,
    /// Only set for `http(s)` URLs.
    #[schema(required = true)]
    pub url: Option<String>,
    #[schema(required = true)]
    pub author: Option<String>,
    #[schema(required = true)]
    pub body: Option<String>,
    /// Short summary from the source; `null` when it provides none.
    #[schema(required = true)]
    pub description: Option<String>,
    /// Publication time as epoch seconds; `null` when the source gives no
    /// parseable date.
    #[schema(required = true)]
    pub published_at: Option<i64>,
    /// When this item was last fetched, as epoch seconds.
    pub fetched_at: i64,
    /// Source-native score (points, stars, favourites); `null` when the
    /// source has none. Scores are not comparable across sources.
    #[schema(required = true)]
    pub score: Option<i64>,
    #[schema(required = true)]
    pub read_at: Option<i64>,
    pub saved: bool,
    pub hidden: bool,
    /// Discussion page when it differs from `url`.
    #[schema(required = true)]
    pub discussion_url: Option<String>,
    /// Other sources carrying the same story (dedupe).
    pub also_in: Vec<String>,
    #[schema(required = true)]
    pub thumbnail_url: Option<String>,
}

/// Fields left out are unchanged.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct ItemPatch {
    pub read: Option<bool>,
    pub saved: Option<bool>,
    pub hidden: Option<bool>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct FeedQuery {
    /// Defaults to 50, capped at 500.
    pub limit: Option<usize>,
    pub offset: Option<usize>,
    /// Search title, body, description, and author.
    pub q: Option<String>,
    /// Only this connector/instance id.
    pub source: Option<String>,
    pub unread: Option<bool>,
    pub saved: Option<bool>,
    pub include_hidden: Option<bool>,
    /// `new` (default), `score`, or `taste` (similar to saved/read).
    pub sort: Option<String>,
    /// `semantic` ranks `q` by embedding similarity instead of substring.
    pub mode: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ClustersQuery {
    pub hours: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Cluster {
    pub items: Vec<FeedItem>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Clusters {
    pub clusters: Vec<Cluster>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ConnectorFetch {
    pub connector_id: String,
    /// Items stored; `null` when the connector failed.
    #[schema(required = true)]
    pub inserted: Option<usize>,
    #[schema(required = true)]
    pub error: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FetchResult {
    pub results: Vec<ConnectorFetch>,
    /// The same text stored in the fetch history, e.g. `hackernews:20 reddit:ERROR HTTP 403`.
    pub summary: String,
}

/// Keeps `javascript:` and other non-web URLs from feeds out of clients' links.
fn is_web_url(url: &str) -> bool {
    let u = url.to_ascii_lowercase();
    u.starts_with("http://") || u.starts_with("https://")
}

impl From<ItemRow> for FeedItem {
    fn from(i: ItemRow) -> Self {
        let url = i.url.trim();
        Self {
            url: is_web_url(url).then(|| url.to_string()),
            source_id: i.source_id,
            external_id: i.external_id,
            title: i.title,
            author: i.author,
            body: i.body,
            description: i.description,
            published_at: i.published_at,
            fetched_at: i.fetched_at,
            score: i.score,
            read_at: i.read_at,
            saved: i.saved,
            hidden: i.hidden,
            discussion_url: i.discussion_url.filter(|u| is_web_url(u)),
            also_in: i.also_in,
            thumbnail_url: i.thumbnail_url.filter(|u| is_web_url(u)),
        }
    }
}

impl From<FetchReport> for FetchResult {
    fn from(report: FetchReport) -> Self {
        let summary = report.summary();
        let results = report
            .outcomes
            .into_iter()
            .map(|o| {
                let (inserted, error) = match o.result {
                    Ok(n) => (Some(n), None),
                    Err(e) => (None, Some(e)),
                };
                ConnectorFetch {
                    connector_id: o.connector_id,
                    inserted,
                    error,
                }
            })
            .collect();
        Self { results, summary }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_urls_are_links() {
        for url in ["http://a.example/", "HTTPS://a.example/x"] {
            assert!(is_web_url(url), "{url}");
        }
        for url in [
            "javascript:alert(1)",
            "data:text/html,x",
            "//a.example",
            "",
            "ftp://x",
        ] {
            assert!(!is_web_url(url), "{url}");
        }
    }
}
