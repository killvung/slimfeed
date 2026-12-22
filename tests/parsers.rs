use feed_aggregator::parsers::*;
use serde_json::json;

#[test]
fn parse_hn_algolia() {
    let v = json!({
        "hits": [{
            "objectID": "42",
            "title": "Rust in 2026",
            "url": "https://example.com/a",
            "author": "pg",
            "created_at": "2026-01-01T00:00:00Z",
            "points": 99
        }]
    });
    let items = parse_hn(&v, 10);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].external_id, "42");
    assert_eq!(items[0].title, "Rust in 2026");
    assert_eq!(items[0].score, Some(99));
}

#[test]
fn parse_lemmy_v3() {
    let v = json!({
        "posts": [{
            "post": {
                "id": 7,
                "name": "Hello Lemmy",
                "url": "https://example.com",
                "body": "hi",
                "published": "2026-01-01T00:00:00Z"
            },
            "creator": { "name": "alice" }
        }]
    });
    let items = parse_lemmy(&v, 10);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].external_id, "7");
    assert_eq!(items[0].author.as_deref(), Some("alice"));
}

#[test]
fn parse_mastodon_fixture() {
    let v = json!([{
        "id": "11",
        "uri": "https://fosstodon.org/@a/11",
        "content": "<p>hello fediverse</p>",
        "created_at": "2026-01-01T00:00:00Z",
        "account": { "username": "bob" }
    }]);
    let items = parse_mastodon(&v, 10);
    assert_eq!(items[0].title, "bob: hello fediverse");
    assert_eq!(items[0].author.as_deref(), Some("bob"));
}

#[test]
fn parse_bluesky_fixture() {
    let v = json!({
        "posts": [{
            "uri": "at://did/x/1",
            "author": { "handle": "a.bsky.social" },
            "record": { "text": "sky post", "createdAt": "2026-01-01T00:00:00Z" }
        }]
    });
    let items = parse_bluesky(&v, 10);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].body.as_deref(), Some("sky post"));
}

#[test]
fn parse_lobsters_and_devto_and_github() {
    let v = json!([{
        "short_id": "abc",
        "title": "Lob",
        "url": "https://example.com",
        "submitter": "u",
        "created_at": "2026-01-01T00:00:00Z",
        "score": 5
    }]);
    assert_eq!(parse_lobsters(&v, 10)[0].external_id, "abc");
    let v = json!([{
        "id": 9,
        "title": "Dev",
        "url": "https://dev.to/x",
        "user": { "username": "ann" },
        "published_at": "2026-01-01T00:00:00Z"
    }]);
    assert_eq!(parse_devto(&v, 10)[0].author.as_deref(), Some("ann"));
    let v = json!({
        "items": [{
            "id": 3,
            "full_name": "o/r",
            "html_url": "https://github.com/o/r",
            "description": "desc",
            "stargazers_count": 12
        }]
    });
    let it = parse_github(&v, 10);
    assert_eq!(it[0].score, Some(12));
    assert_eq!(it[0].title, "o/r");
}

#[test]
fn parse_stackexchange_wikipedia_discourse_openalex() {
    let v = json!({
        "items": [{
            "question_id": 5,
            "title": "Q?",
            "link": "https://so/q5",
            "owner": { "display_name": "sam" },
            "creation_date": 1700000000,
            "score": 3
        }]
    });
    assert_eq!(parse_stackexchange(&v, 10)[0].external_id, "5");
    let v = json!({
        "query": {
            "recentchanges": [{
                "revid": 1,
                "title": "Page",
                "user": "ed",
                "timestamp": 1700000000
            }]
        }
    });
    assert_eq!(parse_wikipedia(&v, 10)[0].title, "Page");
    let v = json!({
        "topic_list": {
            "topics": [{
                "id": 2,
                "title": "Meta topic",
                "slug": "meta",
                "created_at": "2026-01-01T00:00:00Z",
                "posts_count": 4
            }]
        }
    });
    let it = parse_discourse(&v, 10);
    assert_eq!(it[0].title, "Meta topic");
    let v = json!({
        "results": [{
            "id": "https://openalex.org/W1",
            "title": "Paper",
            "doi": "10.1/x",
            "publication_date": "2026-01-01",
            "cited_by_count": 8
        }]
    });
    let it = parse_openalex(&v, 10);
    assert_eq!(it[0].score, Some(8));
}

#[test]
fn parse_rss_and_atom_and_arxiv() {
    let rss = r#"<?xml version="1.0"?><rss version="2.0"><channel><item><title>BBC One</title><link>https://bbc/1</link><guid>g1</guid><description>desc</description><author>bbc</author><pubDate>Mon, 21 Dec 2026 00:00:00 GMT</pubDate></item></channel></rss>"#;
    let items = parse_feed_xml(rss, 10);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].title, "BBC One");
    assert_eq!(items[0].external_id, "g1");

    let atom = r#"<feed xmlns="http://www.w3.org/2005/Atom"><entry><id>urn:1</id><title>Vid</title><link rel="alternate" href="https://yt/1"/><summary>s</summary><published>2026-01-01T00:00:00Z</published><author><name>chan</name></author></entry></feed>"#;
    let items = parse_feed_xml(atom, 10);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].url, "https://yt/1");
}

#[test]
fn parse_respects_limit_and_skips_garbage() {
    let v = json!({
        "hits": [
            { "objectID": "1", "title": "a" },
            { "objectID": "2", "title": "b" },
            {}
        ]
    });
    assert_eq!(parse_hn(&v, 1).len(), 1);
    assert_eq!(parse_hn(&json!({ "nope": 1 }), 10).len(), 0);
}

#[test]
fn registry_has_18_plus_connectors_and_unique_ids() {
    let all = feed_aggregator::connectors::all();
    assert!(all.len() >= 18, "got {}", all.len());
    let mut ids: Vec<_> = all.iter().map(|c| c.id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), all.len(), "duplicate connector ids");
    for required in [
        "lemmy",
        "hackernews",
        "rss_bbc",
        "mastodon",
        "bluesky",
        "custom_rss",
    ] {
        assert!(all.iter().any(|c| c.id == required), "missing {required}");
    }
}
