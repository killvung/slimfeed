const SPEC_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/frontend/openapi.json");

#[test]
fn committed_openapi_spec_matches_generated() {
    let generated = serde_json::to_value(feed_aggregator::app::openapi()).unwrap();
    let committed = std::fs::read_to_string(SPEC_PATH)
        .unwrap_or_else(|e| panic!("cannot read {SPEC_PATH}: {e}"));
    let committed: serde_json::Value = serde_json::from_str(&committed).unwrap();
    assert!(
        generated == committed,
        "frontend/openapi.json is stale; regenerate it with \
         `cargo run -q --bin gen_openapi > frontend/openapi.json`"
    );
}
