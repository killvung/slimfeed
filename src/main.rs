use slimfeed::app::{router, AppState};
use slimfeed::config::Config;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("slimfeed=info,tower_http=debug")),
        )
        .init();

    let cfg = Config::from_env();
    let state = AppState::from_config(&cfg).expect("db init");
    let app = router(state);
    let listener = tokio::net::TcpListener::bind((cfg.host.as_str(), cfg.port))
        .await
        .expect("bind");
    tracing::info!(
        "slimfeed listening on http://{}:{} db={}",
        cfg.host,
        cfg.port,
        cfg.db_path
    );

    axum::serve(listener, app).await.expect("serve");
}
