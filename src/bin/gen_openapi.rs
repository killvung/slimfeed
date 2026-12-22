//! Prints the `/api` OpenAPI spec: `cargo run -q --bin gen_openapi > frontend/openapi.json`.

fn main() {
    let spec = feed_aggregator::app::openapi()
        .to_pretty_json()
        .expect("serialize OpenAPI spec");
    println!("{spec}");
}
