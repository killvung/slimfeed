#[tokio::main]
async fn main() {
    let db_path = std::env::var("DB_PATH").unwrap_or_else(|_| "feeds.db".into());
    let host = std::env::var("HOST").unwrap_or_else(|_| "127.0.0.1".into());
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3000);
    let state = feed_aggregator::app::AppState::new(&db_path).expect("db init");
    let app = feed_aggregator::app::router(state);
    let listener = tokio::net::TcpListener::bind((host.as_str(), port))
        .await
        .expect("bind");
    println!("feed-aggregator listening on http://{host}:{port} db={db_path}");

    axum::serve(listener, app).await.expect("serve");
}
