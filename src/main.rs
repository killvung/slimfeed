use feed_aggregator::app::{router, AppState};
use feed_aggregator::config::Config;

#[tokio::main]
async fn main() {
    let cfg = Config::from_env();
    let state = AppState::from_config(&cfg).expect("db init");
    let app = router(state);
    let listener = tokio::net::TcpListener::bind((cfg.host.as_str(), cfg.port))
        .await
        .expect("bind");
    println!(
        "feed-aggregator listening on http://{}:{} db={}",
        cfg.host, cfg.port, cfg.db_path
    );

    axum::serve(listener, app).await.expect("serve");
}
