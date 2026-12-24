use serde_json::json;

use super::{ConfigField, ConnectorDef, Engine};

const INSTANCE: &[ConfigField] = &[ConfigField::url(
    "instance",
    "Instance URL",
    "https://example.social",
)];
const QUERY: &[ConfigField] = &[ConfigField::query("query", "Search query", "technology")];
const FEED_URL: &[ConfigField] = &[ConfigField::url(
    "url",
    "Feed URL",
    "https://example.com/feed.xml",
)];
const SUBREDDIT: &[ConfigField] = &[ConfigField::subreddit()];

pub fn all() -> Vec<ConnectorDef> {
    vec![
        ConnectorDef::new(
            "lemmy",
            "Lemmy (lemmy.world)",
            "social/forum",
            Engine::Lemmy,
            "Local posts from lemmy.world (keyless v3 API)",
        )
        .default_enabled()
        .config(json!({"instance":"https://lemmy.world"}))
        .fields(INSTANCE),
        ConnectorDef::new(
            "lemmy_shitjustworks",
            "Lemmy (sh.itjust.works)",
            "social/forum",
            Engine::Lemmy,
            "Local posts from sh.itjust.works",
        )
        .config(json!({"instance":"https://sh.itjust.works"}))
        .fields(INSTANCE),
        ConnectorDef::new(
            "hackernews",
            "Hacker News",
            "news/forum",
            Engine::Hn,
            "Algolia front-page search (keyless)",
        )
        .default_enabled(),
        ConnectorDef::new(
            "mastodon",
            "Mastodon (Fosstodon)",
            "social",
            Engine::Mastodon,
            "Public timeline; instance configurable (mastodon.social requires auth)",
        )
        .config(json!({"instance":"https://fosstodon.org"}))
        .fields(INSTANCE),
        ConnectorDef::new(
            "bluesky",
            "Bluesky",
            "social",
            Engine::Bluesky,
            "Public post search via api.bsky.app; query configurable",
        )
        .config(json!({"query":"technology"}))
        .fields(QUERY),
        ConnectorDef::new(
            "lobsters",
            "Lobsters",
            "forum",
            Engine::Lobsters,
            "Hottest stories JSON (keyless)",
        ),
        ConnectorDef::new(
            "devto",
            "Dev.to",
            "blog",
            Engine::Devto,
            "Latest articles API (keyless)",
        ),
        ConnectorDef::new(
            "github",
            "GitHub Repositories",
            "code",
            Engine::Github,
            "Repo search by config query (unauth rate-limited)",
        )
        .config(json!({"query":"language:rust"}))
        .fields(QUERY),
        ConnectorDef::new(
            "stackexchange",
            "Stack Exchange",
            "qa",
            Engine::StackExchange,
            "StackOverflow newest activity (unauth throttled)",
        ),
        ConnectorDef::new(
            "wikipedia",
            "Wikipedia Recent Changes",
            "wiki",
            Engine::Wikipedia,
            "Recent edits feed (keyless)",
        ),
        ConnectorDef::new(
            "arxiv",
            "arXiv",
            "papers",
            Engine::Arxiv,
            "arXiv API search; query configurable",
        )
        .config(json!({"query":"rust programming"}))
        .fields(QUERY),
        ConnectorDef::new(
            "openalex",
            "OpenAlex",
            "papers",
            Engine::OpenAlex,
            "Most recent scholarly works (keyless)",
        ),
        ConnectorDef::new(
            "discourse",
            "Discourse (Meta)",
            "forum",
            Engine::Discourse,
            "latest.json of meta.discourse.org; instance configurable",
        )
        .config(json!({"instance":"https://meta.discourse.org"}))
        .fields(INSTANCE),
        ConnectorDef::new(
            "rss_bbc",
            "BBC News RSS",
            "news",
            Engine::Rss,
            "BBC top-stories RSS",
        )
        .default_enabled()
        .config(json!({"url":"https://feeds.bbci.co.uk/news/rss.xml"}))
        .fields(FEED_URL),
        ConnectorDef::new(
            "rss_npr",
            "NPR RSS",
            "news",
            Engine::Rss,
            "NPR top-stories RSS",
        )
        .config(json!({"url":"https://feeds.npr.org/1001/rss.xml"}))
        .fields(FEED_URL),
        ConnectorDef::new(
            "rss_aljazeera",
            "Al Jazeera RSS",
            "news",
            Engine::Rss,
            "Al Jazeera all-news RSS",
        )
        .config(json!({"url":"https://www.aljazeera.com/xml/rss/all.xml"}))
        .fields(FEED_URL),
        ConnectorDef::new(
            "rss_guardian",
            "The Guardian RSS",
            "news",
            Engine::Rss,
            "Guardian world-news RSS",
        )
        .config(json!({"url":"https://www.theguardian.com/world/rss"}))
        .fields(FEED_URL),
        ConnectorDef::new(
            "rss_googlenews",
            "Google News RSS",
            "news",
            Engine::Rss,
            "Google News search RSS; url configurable",
        )
        .config(json!({
            "url": "https://news.google.com/rss/search?q=technology&hl=en-US&gl=US&ceid=US:en"
        }))
        .fields(FEED_URL),
        ConnectorDef::new(
            "rss_youtube",
            "YouTube RSS",
            "video",
            Engine::Rss,
            "YouTube channel RSS (Fireship default); url configurable",
        )
        .config(json!({
            "url": "https://www.youtube.com/feeds/videos.xml?channel_id=UCsBjURrPoezykLs9EqgamOA"
        }))
        .fields(FEED_URL),
        ConnectorDef::new(
            "custom_rss",
            "Custom RSS/Atom",
            "news",
            Engine::Rss,
            "Any RSS/Atom URL you supply in config",
        )
        .config(json!({"url":"https://hnrss.org/frontpage"}))
        .fields(FEED_URL),
        ConnectorDef::new(
            "reddit",
            "Reddit (experimental)",
            "social/forum",
            Engine::Reddit,
            "r/<sub> hot.json; upstream often 403 unauthenticated",
        )
        .config(json!({"subreddit":"rust"}))
        .fields(SUBREDDIT),
    ]
}
