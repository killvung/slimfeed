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
#[ignore = "known bug: wikipedia timestamp is an ISO string but is read as an integer"]
fn parse_wikipedia_real_timestamp_and_encoded_title() {
    let v = json!({
        "query": {
            "recentchanges": [{
                "type": "edit",
                "title": "C++ / What?",
                "revid": 1,
                "user": "ed",
                "timestamp": "2026-12-21T00:00:00Z"
            }]
        }
    });
    let it = parse_wikipedia(&v, 10);
    assert_eq!(it[0].published_at.as_deref(), Some("2026-12-21T00:00:00Z"));
    assert!(
        !it[0].url.contains('?'),
        "title not URL-encoded: {}",
        it[0].url
    );
}

#[test]
#[ignore = "known bug: lobsters text posts have an empty url instead of comments_url"]
fn parse_lobsters_text_post_falls_back_to_comments_url() {
    let v = json!([{
        "short_id": "x1",
        "title": "What are you doing this week?",
        "url": "",
        "comments_url": "https://lobste.rs/s/x1/what_are_you_doing_this_week"
    }]);
    assert_eq!(
        parse_lobsters(&v, 10)[0].url,
        "https://lobste.rs/s/x1/what_are_you_doing_this_week"
    );
}

#[test]
#[ignore = "known bug: HTML entities are never decoded"]
fn entities_are_decoded() {
    let v = json!({
        "items": [{
            "question_id": 5,
            "title": "Why does &quot;x&quot; =&gt; y &amp; z?",
            "link": "https://so/q5"
        }]
    });
    assert_eq!(
        parse_stackexchange(&v, 10)[0].title,
        r#"Why does "x" => y & z?"#
    );

    let rss = r#"<rss><channel><item><title>Libya</title><link>https://aj/1</link><description><![CDATA[Libya&#039;s commander]]></description></item></channel></rss>"#;
    assert_eq!(
        parse_feed_xml(rss, 10)[0].body.as_deref(),
        Some("Libya's commander")
    );

    let v = json!([{
        "id": "1",
        "uri": "https://m/1",
        "content": "<p>it&#39;s here</p>",
        "account": { "username": "a" }
    }]);
    assert_eq!(parse_mastodon(&v, 10)[0].body.as_deref(), Some("it's here"));
}

#[test]
#[ignore = "known bug: an unknown entity drops the item's title, so the item is skipped"]
fn feed_xml_keeps_items_with_html_entities() {
    let rss = r#"<rss><channel><item><title>Caf&eacute;&nbsp;news</title><link>https://x/1</link></item><item><title>Plain</title><link>https://x/2</link></item></channel></rss>"#;
    let items = parse_feed_xml(rss, 10);
    assert_eq!(items.len(), 2, "got {items:?}");
}

#[test]
#[ignore = "known bug: any XML error stops parsing, losing every later item"]
fn feed_xml_recovers_after_malformed_item() {
    let rss = r#"<rss><channel><item><title>One</title><link>https://x/1</link></item><item><title>Two</title><description>a </b> b</description></item><item><title>Three</title><link>https://x/3</link></item></channel></rss>"#;
    let titles: Vec<_> = parse_feed_xml(rss, 10)
        .into_iter()
        .map(|i| i.title)
        .collect();
    assert!(titles.contains(&"Three".to_string()), "got {titles:?}");
}

#[tokio::test]
#[ignore = "known bug: discourse links always point at meta.discourse.org"]
async fn discourse_links_use_configured_instance() {
    let app = axum::Router::new().route(
        "/latest.json",
        axum::routing::get(|| async {
            axum::Json(json!({
                "topic_list": { "topics": [{ "id": 9, "title": "Hi", "slug": "hi" }] }
            }))
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let instance = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    let all = feed_aggregator::connectors::all();
    let def = all.iter().find(|c| c.id == "discourse").unwrap();
    let items = feed_aggregator::connectors::fetch_one(
        &reqwest::Client::new(),
        def,
        &json!({ "instance": instance }),
        10,
    )
    .await
    .unwrap();
    assert_eq!(items[0].url, format!("{instance}/t/hi/9"));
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
