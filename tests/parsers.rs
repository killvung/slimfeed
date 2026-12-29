use serde_json::json;
use slimfeed::parsers::*;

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
    let it = parse_discourse(&v, "https://meta.discourse.org/", 10);
    assert_eq!(it[0].title, "Meta topic");
    assert_eq!(it[0].url, "https://meta.discourse.org/t/meta/2");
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
fn parse_wikipedia_log_entries_get_distinct_ids() {
    let v = json!({
        "query": {
            "recentchanges": [
                { "type": "log", "title": "File:A.png", "rcid": 101, "revid": 0, "timestamp": "2026-12-21T00:00:00Z" },
                { "type": "log", "title": "File:B.png", "rcid": 102, "revid": 0, "timestamp": "2026-12-21T00:00:01Z" }
            ]
        }
    });
    let it = parse_wikipedia(&v, 10);
    assert_ne!(it[0].external_id, it[1].external_id);
}

#[test]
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
        parse_feed_xml(rss, 10)[0].description.as_deref(),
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
fn feed_xml_keeps_items_with_html_entities() {
    let rss = r#"<rss><channel><item><title>Caf&eacute;&nbsp;news</title><link>https://x/1</link></item><item><title>Plain</title><link>https://x/2</link></item></channel></rss>"#;
    let items = parse_feed_xml(rss, 10);
    assert_eq!(items.len(), 2, "got {items:?}");
}

#[test]
fn feed_xml_recovers_after_malformed_item() {
    let rss = r#"<rss><channel><item><title>One</title><link>https://x/1</link></item><item><title>Two</title><description>a </b> b</description></item><item><title>Three</title><link>https://x/3</link></item></channel></rss>"#;
    let titles: Vec<_> = parse_feed_xml(rss, 10)
        .into_iter()
        .map(|i| i.title)
        .collect();
    assert!(titles.contains(&"Three".to_string()), "got {titles:?}");
}

#[tokio::test]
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

    let all = slimfeed::connectors::all();
    let def = all.iter().find(|c| c.id == "discourse").unwrap();
    let items = slimfeed::connectors::fetch_one(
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
fn stackexchange_epoch_date_and_encoded_owner() {
    let v = json!({
        "items": [{
            "question_id": 5,
            "title": "Q",
            "link": "https://so/q5",
            "owner": { "display_name": "Ren&#233;e O&#39;Brien" },
            "creation_date": 1366089591
        }]
    });
    let it = parse_stackexchange(&v, 10);
    assert_eq!(
        it[0].published_at.as_deref(),
        Some("2013-04-16T05:19:51+00:00")
    );
    assert_eq!(it[0].author.as_deref(), Some("Renée O'Brien"));
}

#[test]
fn wikipedia_integer_timestamp_is_tolerated_and_title_encoded() {
    let v = json!({
        "query": {
            "recentchanges": [{
                "revid": 2,
                "title": "AT&T #1 100%",
                "timestamp": 0
            }]
        }
    });
    let it = parse_wikipedia(&v, 10);
    assert_eq!(
        it[0].url,
        "https://en.wikipedia.org/wiki/AT%26T_%231_100%25"
    );
    assert_eq!(
        it[0].published_at.as_deref(),
        Some("1970-01-01T00:00:00+00:00")
    );
}

#[test]
fn decode_entities_numeric_named_and_unknown() {
    assert_eq!(
        decode_entities("&#x41;&#66;&hellip;&mdash;&copy; &bogus; AT&T & &#xZZ;"),
        "AB…—© &bogus; AT&T & &#xZZ;"
    );
    assert_eq!(strip_html("<b>a &lt;i&gt; b</b>"), "a <i> b");
    assert_eq!(strip_html("x&nbsp;&nbsp;y"), "x y");
}

#[test]
fn decode_entities_at_scan_boundary() {
    // Longest accepted entity name is 32 chars; one char longer is literal
    // text, and a later real entity still decodes.
    let at_limit = format!("&{};", "a".repeat(32));
    assert_eq!(decode_entities(&at_limit), at_limit);
    let over_limit = format!("&{}; &amp;", "a".repeat(33));
    assert_eq!(
        decode_entities(&over_limit),
        format!("&{}; &", "a".repeat(33))
    );
    // Semicolon far beyond the entity window must not swallow the text.
    let far = format!("&{}; &lt;", "x".repeat(500));
    assert_eq!(decode_entities(&far), format!("&{}; <", "x".repeat(500)));
    assert_eq!(decode_entities("&; &"), "&; &");
    assert_eq!(decode_entities("trailing &amp"), "trailing &amp");
}

#[test]
fn decode_entities_many_bare_ampersands() {
    // Regression: bare '&' with no later ';' used to rescan the whole
    // remainder per ampersand (quadratic). Output must be unchanged.
    let input = "&".repeat(100_000);
    assert_eq!(decode_entities(&input), input);
    let mixed = format!("{} &amp; tail", "&".repeat(50_000));
    assert_eq!(
        decode_entities(&mixed),
        format!("{} & tail", "&".repeat(50_000))
    );
}

#[test]
fn feed_xml_escaped_html_description_and_bare_ampersand() {
    let rss = r#"<rss><channel><item><title>AT&T &amp; co</title><link>https://x/1</link><description>&lt;p&gt;Tom &amp;amp; Jerry&lt;/p&gt;</description><creator>Ann</creator></item></channel></rss>"#;
    let it = parse_feed_xml(rss, 10);
    assert_eq!(it[0].title, "AT&T & co");
    assert_eq!(it[0].description.as_deref(), Some("Tom & Jerry"));
    assert_eq!(it[0].author.as_deref(), Some("Ann"));
}

#[test]
fn feed_xml_continues_past_errors_and_terminates_on_truncation() {
    let rss = r#"</junk><rss><channel><item><title>A</title><link>https://x/a</link></item><item><title>B</title><li"#;
    let titles: Vec<_> = parse_feed_xml(rss, 10)
        .into_iter()
        .map(|i| i.title)
        .collect();
    assert_eq!(titles, ["A"]);
}

#[tokio::test]
async fn reddit_subreddit_cannot_traverse_paths() {
    let all = slimfeed::connectors::all();
    let def = all.iter().find(|c| c.id == "reddit").unwrap();
    for sub in ["../../x", "rust/../x", "a?b", "a b"] {
        let res = slimfeed::connectors::fetch_one(
            &reqwest::Client::new(),
            def,
            &json!({ "subreddit": sub }),
            10,
        )
        .await;
        assert!(
            res.as_ref()
                .is_err_and(|e| e.to_string().contains("invalid subreddit")),
            "{sub}: {res:?}"
        );
    }
}

#[test]
fn registry_has_18_plus_connectors_and_unique_ids() {
    let all = slimfeed::connectors::all();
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

#[test]
fn devto_and_github_description_moves_out_of_body() {
    let v = json!([{
        "id": 9,
        "title": "Dev",
        "url": "https://dev.to/x",
        "description": "A short intro"
    }]);
    let it = parse_devto(&v, 10);
    assert_eq!(it[0].description.as_deref(), Some("A short intro"));
    assert_eq!(it[0].body, None);

    let v = json!({
        "items": [{
            "id": 3,
            "full_name": "o/r",
            "html_url": "https://github.com/o/r",
            "description": "A repo"
        }]
    });
    let it = parse_github(&v, 10);
    assert_eq!(it[0].description.as_deref(), Some("A repo"));
    assert_eq!(it[0].body, None);
}

#[test]
fn feed_xml_splits_description_from_content() {
    let rss = r#"<rss xmlns:content="http://purl.org/rss/1.0/modules/content/"><channel><item><title>T</title><link>https://x/1</link><description>Short &lt;b&gt;teaser&lt;/b&gt;</description><content:encoded><![CDATA[<p>Full article</p>]]></content:encoded></item></channel></rss>"#;
    let it = parse_feed_xml(rss, 10);
    assert_eq!(it[0].description.as_deref(), Some("Short teaser"));
    assert_eq!(it[0].body.as_deref(), Some("Full article"));

    let atom = r#"<feed xmlns="http://www.w3.org/2005/Atom"><entry><id>urn:1</id><title>A</title><summary>The abstract</summary><content type="html">&lt;p&gt;Everything&lt;/p&gt;</content></entry></feed>"#;
    let it = parse_feed_xml(atom, 10);
    assert_eq!(it[0].description.as_deref(), Some("The abstract"));
    assert_eq!(it[0].body.as_deref(), Some("Everything"));
}

#[test]
fn lemmy_description_from_link_embed() {
    let v = json!({
        "posts": [{
            "post": {
                "id": 7,
                "name": "Link post",
                "url": "https://example.com",
                "embed_description": "Preview text"
            }
        }]
    });
    assert_eq!(
        parse_lemmy(&v, 10)[0].description.as_deref(),
        Some("Preview text")
    );
}

#[test]
fn mastodon_description_from_link_card() {
    let v = json!([{
        "id": "11",
        "uri": "https://fosstodon.org/@a/11",
        "content": "<p>look</p>",
        "card": { "description": "Card &amp; <b>text</b>" }
    }]);
    assert_eq!(
        parse_mastodon(&v, 10)[0].description.as_deref(),
        Some("Card & text")
    );
}

#[test]
fn bluesky_description_from_external_embed() {
    let v = json!({
        "posts": [
            {
                "uri": "at://did/x/1",
                "record": { "text": "view embed" },
                "embed": { "external": { "description": "From view" } }
            },
            {
                "uri": "at://did/x/2",
                "record": {
                    "text": "record embed",
                    "embed": { "external": { "description": "From record" } }
                }
            }
        ]
    });
    let it = parse_bluesky(&v, 10);
    assert_eq!(it[0].description.as_deref(), Some("From view"));
    assert_eq!(it[1].description.as_deref(), Some("From record"));
}

#[test]
fn lobsters_description_plain() {
    let v = json!([
        { "short_id": "a", "title": "With", "url": "https://x", "description_plain": "Text post body" },
        { "short_id": "b", "title": "Without", "url": "https://y", "description_plain": "" }
    ]);
    let it = parse_lobsters(&v, 10);
    assert_eq!(it[0].description.as_deref(), Some("Text post body"));
    assert_eq!(it[1].description, None);
}

#[test]
fn wikipedia_description_is_edit_comment() {
    let v = json!({
        "query": {
            "recentchanges": [{
                "rcid": 1,
                "title": "Page",
                "comment": "fix typo",
                "timestamp": "2026-12-21T00:00:00Z"
            }]
        }
    });
    assert_eq!(
        parse_wikipedia(&v, 10)[0].description.as_deref(),
        Some("fix typo")
    );

    let all = slimfeed::connectors::all();
    let def = all.iter().find(|c| c.id == "wikipedia").unwrap();
    let url = def.engine.url(&json!({}), 10).unwrap();
    assert!(url.contains("rcprop=") && url.contains("comment"), "{url}");
}

#[test]
fn discourse_description_is_decoded_excerpt() {
    let v = json!({
        "topic_list": {
            "topics": [{ "id": 2, "title": "T", "slug": "t", "excerpt": "Tips &amp; tricks&hellip;" }]
        }
    });
    assert_eq!(
        parse_discourse(&v, "https://meta.discourse.org", 10)[0]
            .description
            .as_deref(),
        Some("Tips & tricks…")
    );
}

#[test]
fn sources_without_native_description_leave_it_empty() {
    let hn = json!({ "hits": [{ "objectID": "1", "title": "a", "story_text": "x" }] });
    assert_eq!(parse_hn(&hn, 10)[0].description, None);
    let se = json!({ "items": [{ "question_id": 1, "title": "q", "link": "https://so/1" }] });
    assert_eq!(parse_stackexchange(&se, 10)[0].description, None);
    let oa = json!({ "results": [{ "id": "https://openalex.org/W1", "title": "p" }] });
    assert_eq!(parse_openalex(&oa, 10)[0].description, None);
    let rd = json!({ "data": { "children": [{ "data": { "id": "r1", "title": "t", "selftext": "self" } }] } });
    let it = parse_reddit(&rd, 10);
    assert_eq!(it[0].description, None);
    assert_eq!(it[0].body.as_deref(), Some("self"));
}

#[test]
fn feed_xml_many_attributes_and_duplicate_href_first_wins() {
    // Regression for RUSTSEC-2026-0194: a hostile tag carrying tens of
    // thousands of attributes must parse in linear time (duplicate-name
    // checking in quick-xml before 0.41 was O(N^2) per tag), and a
    // duplicated href keeps the first value, as before.
    let mut junk = String::new();
    for i in 0..20_000 {
        junk.push_str(&format!(" a{i}=\"x\""));
    }
    let atom = format!(
        "<feed><entry><title>T</title><link href=\"https://first.example/\" \
         href=\"https://second.example/\"{junk}/></entry></feed>"
    );
    let items = parse_feed_xml(&atom, 10);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].url, "https://first.example/");
}
