//! OPML subscription lists: parse outlines with an `xmlUrl`, render the
//! user's RSS sources back out. Deliberately small; folders flatten.

use quick_xml::events::Event;
use quick_xml::{Reader, XmlVersion};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpmlEntry {
    pub name: String,
    pub url: String,
}

/// Every outline carrying an `xmlUrl`, in document order. Errors only when
/// the document is not OPML at all (no `<opml>` root), so a stray HTML page
/// pasted into the import box fails loudly instead of importing nothing.
pub fn parse_opml(xml: &str) -> Result<Vec<OpmlEntry>, String> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut buf = Vec::new();
    let mut saw_root = false;
    let mut entries = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_lowercase();
                if tag == "opml" {
                    saw_root = true;
                } else if tag == "outline" {
                    let mut url = None;
                    let mut name = None;
                    for attr in e.attributes().flatten() {
                        let key = String::from_utf8_lossy(attr.key.as_ref()).to_lowercase();
                        let value = attr
                            .normalized_value(XmlVersion::Implicit1_0)
                            .map(|v| v.into_owned())
                            .unwrap_or_default();
                        match key.as_str() {
                            "xmlurl" => url = Some(value),
                            "title" | "text" if name.is_none() => name = Some(value),
                            _ => {}
                        }
                    }
                    if let Some(url) = url.filter(|u| !u.trim().is_empty()) {
                        entries.push(OpmlEntry {
                            name: name.unwrap_or_else(|| url.clone()),
                            url: url.trim().to_string(),
                        });
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("invalid OPML: {e}")),
            _ => {}
        }
        buf.clear();
    }
    if !saw_root {
        return Err("not an OPML document".into());
    }
    Ok(entries)
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn render_opml(entries: &[OpmlEntry]) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<opml version=\"2.0\">\n<head><title>slimfeed subscriptions</title></head>\n<body>\n",
    );
    for e in entries {
        out.push_str(&format!(
            "<outline type=\"rss\" text=\"{}\" title=\"{}\" xmlUrl=\"{}\"/>\n",
            escape(&e.name),
            escape(&e.name),
            escape(&e.url)
        ));
    }
    out.push_str("</body>\n</opml>\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nested_outlines_and_entities() {
        let entries = parse_opml(
            r#"<opml><body><outline text="Folder">
              <outline type="rss" text="Tom &amp; Jerry" xmlUrl="https://x.example/f?a=1&amp;b=2"/>
              <outline text="No feed"/>
            </outline></body></opml>"#,
        )
        .unwrap();
        assert_eq!(
            entries,
            [OpmlEntry {
                name: "Tom & Jerry".into(),
                url: "https://x.example/f?a=1&b=2".into()
            }]
        );
    }

    #[test]
    fn many_attributes_and_duplicate_xml_url_first_wins() {
        // Regression for RUSTSEC-2026-0194 (quadratic duplicate-attribute
        // checking in quick-xml before 0.41); first xmlUrl wins, as before.
        let mut junk = String::new();
        for i in 0..20_000 {
            junk.push_str(&format!(" a{i}=\"x\""));
        }
        let xml = format!(
            "<opml><body><outline text=\"Feed\" xmlUrl=\"https://first.example/f\" \
             xmlUrl=\"https://second.example/f\"{junk}/></body></opml>"
        );
        let entries = parse_opml(&xml).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].url, "https://first.example/f");
    }

    #[test]
    fn rejects_non_opml() {
        assert!(parse_opml("hello").is_err());
        assert!(parse_opml("<html><body>x</body></html>").is_err());
    }

    #[test]
    fn render_round_trips() {
        let entries = vec![OpmlEntry {
            name: "A & B".into(),
            url: "https://x.example/f?a=1&b=2".into(),
        }];
        assert_eq!(parse_opml(&render_opml(&entries)).unwrap(), entries);
    }
}
