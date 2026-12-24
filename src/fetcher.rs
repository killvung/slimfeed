use std::time::Duration;

use futures::stream::{self, StreamExt};

use crate::connectors::{self, FetchError};
use crate::db::{Db, DbResult};

const FETCH_TIMEOUT: Duration = Duration::from_secs(20);
const ITEMS_PER_CONNECTOR: usize = 20;
/// Bounds simultaneous upstream requests (and their response bodies) no
/// matter how many connectors a user enables.
const MAX_CONCURRENT_FETCHES: usize = 4;

#[derive(Debug)]
pub struct FetchReport {
    pub outcomes: Vec<ConnectorOutcome>,
}

#[derive(Debug)]
pub struct ConnectorOutcome {
    pub connector_id: String,
    /// Items stored, or why the fetch or store failed.
    pub result: Result<usize, String>,
}

impl FetchReport {
    /// E.g. `hackernews:20 reddit:ERROR HTTP 403`; stored as the fetch history entry.
    pub fn summary(&self) -> String {
        if self.outcomes.is_empty() {
            return "no connectors enabled".to_string();
        }
        self.outcomes
            .iter()
            .map(|o| match &o.result {
                Ok(n) => format!("{}:{n}", o.connector_id),
                Err(e) => format!("{}:ERROR {e}", o.connector_id),
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// Fetches every enabled connector for the user concurrently, stores the items,
/// records per-connector health, and records the run. Conditional requests use
/// the stored ETag/Last-Modified, so unchanged sources cost a 304.
pub async fn fetch_all(db: &Db, client: &reqwest::Client, user_id: i64) -> DbResult<FetchReport> {
    let defs = connectors::all();
    let futs = connectors::for_user(db, user_id)?
        .into_iter()
        .filter(|uc| uc.enabled)
        .filter_map(|uc| {
            let def = connectors::def_for(&defs, &uc)?;
            Some(async move {
                let fetched = tokio::time::timeout(
                    FETCH_TIMEOUT,
                    connectors::fetch_one_conditional(
                        client,
                        def,
                        &uc.config,
                        ITEMS_PER_CONNECTOR,
                        uc.etag.as_deref(),
                        uc.last_modified.as_deref(),
                    ),
                )
                .await
                .unwrap_or(Err(FetchError::Timeout));
                (uc.connector_id, fetched)
            })
        });
    // buffered keeps registry order in the report while capping concurrency.
    let results: Vec<_> = stream::iter(futs)
        .buffered(MAX_CONCURRENT_FETCHES)
        .collect()
        .await;

    let mut outcomes = Vec::new();
    for (id, fetched) in results {
        let result = match fetched {
            Ok(f) => {
                let stored = if f.not_modified {
                    Ok(0)
                } else {
                    db.upsert_items(user_id, &id, &f.items)
                };
                match stored {
                    Ok(n) => {
                        let validators = if f.not_modified {
                            None
                        } else {
                            Some((&f.etag, &f.last_modified))
                        };
                        if let Err(e) = db.record_connector_fetch(user_id, &id, None, validators) {
                            tracing::error!(connector = %id, error = %e, "recording health failed");
                        }
                        Ok(n)
                    }
                    Err(e) => {
                        tracing::error!(connector = %id, error = %e, "storing items failed");
                        Err(e.to_string())
                    }
                }
            }
            Err(e) => {
                tracing::warn!(connector = %id, error = %e, "fetch failed");
                let msg = e.to_string();
                if let Err(db_err) = db.record_connector_fetch(user_id, &id, Some(&msg), None) {
                    tracing::error!(connector = %id, error = %db_err, "recording health failed");
                }
                Err(msg)
            }
        };
        outcomes.push(ConnectorOutcome {
            connector_id: id,
            result,
        });
    }
    tracing::info!(user_id, connectors = outcomes.len(), "fetch run finished");
    let report = FetchReport { outcomes };
    db.record_fetch(user_id, &report.summary())?;
    Ok(report)
}

/// One scheduled pass over every user. Sequential per user; the per-user
/// fetch already caps upstream concurrency.
pub async fn fetch_all_users(db: &Db, client: &reqwest::Client) -> DbResult<usize> {
    let mut runs = 0;
    for user_id in db.all_user_ids()? {
        match fetch_all(db, client, user_id).await {
            Ok(_) => runs += 1,
            Err(e) => tracing::error!(user_id, error = %e, "scheduled fetch failed"),
        }
    }
    Ok(runs)
}

/// Retention pass after a fetch; 0 days keeps everything.
pub fn prune(db: &Db, retention_days: u64) {
    if retention_days == 0 {
        return;
    }
    let cutoff = chrono::Utc::now().timestamp() - (retention_days as i64) * 86_400;
    match db.prune_items(cutoff) {
        Ok(0) => {}
        Ok(n) => tracing::info!(pruned = n, retention_days, "retention prune"),
        Err(e) => tracing::error!(error = %e, "retention prune failed"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(outcomes: &[(&str, Result<usize, &str>)]) -> FetchReport {
        FetchReport {
            outcomes: outcomes
                .iter()
                .map(|(id, r)| ConnectorOutcome {
                    connector_id: id.to_string(),
                    result: r.map_err(str::to_string),
                })
                .collect(),
        }
    }

    #[test]
    fn summary_lists_inserted_counts() {
        assert_eq!(
            report(&[("hackernews", Ok(20)), ("lemmy", Ok(0))]).summary(),
            "hackernews:20 lemmy:0"
        );
    }

    #[test]
    fn summary_lists_errors() {
        assert_eq!(
            report(&[("reddit", Err("HTTP 403 Forbidden"))]).summary(),
            "reddit:ERROR HTTP 403 Forbidden"
        );
    }

    #[test]
    fn summary_mixes_counts_and_errors_in_order() {
        assert_eq!(
            report(&[("a", Ok(3)), ("b", Err("timeout")), ("c", Ok(1))]).summary(),
            "a:3 b:ERROR timeout c:1"
        );
    }

    #[test]
    fn summary_of_empty_run() {
        assert_eq!(report(&[]).summary(), "no connectors enabled");
    }
}
