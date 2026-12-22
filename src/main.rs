#[tokio::main]
async fn main() {
    let db_path = std::env::var("DB_PATH").unwrap_or_else(|_| "feeds.db".into());
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3000);
    let state = feed_aggregator::app::AppState::new(&db_path).expect("db init");
    let app = feed_aggregator::app::router(state);
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port))
        .await
        .expect("bind");
    println!("feed-aggregator listening on http://0.0.0.0:{port} db={db_path}");

    axum::serve(listener, app).await.expect("serve");
}
