use slimfeed::app::{router, AppState};
use slimfeed::config::Config;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("slimfeed=info")),
        )
        .init();

    let cfg = Config::from_env();
    let state = AppState::from_config(&cfg).expect("db init");
    if cfg.fetch_interval_secs > 0 {
        let db = state.db.clone();
        let client = state.client.clone();
        let fetch_semaphore = state.fetch_semaphore.clone();
        let period = std::time::Duration::from_secs(cfg.fetch_interval_secs);
        let retention_days = cfg.retention_days;
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(period);
            tick.tick().await; // first tick is immediate; wait a full period
            loop {
                tick.tick().await;
                slimfeed::fetcher::prune(&db, retention_days);
                match slimfeed::fetcher::fetch_all_users(&db, &client, &fetch_semaphore).await {
                    Ok(runs) => tracing::info!(runs, "scheduled fetch finished"),
                    Err(e) => tracing::error!(error = %e, "scheduled fetch failed"),
                }
            }
        });
        tracing::info!(
            interval_secs = cfg.fetch_interval_secs,
            "scheduled fetch enabled"
        );
    }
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
