use std::collections::HashMap;
use std::time::Duration;

use futures::stream::{self, StreamExt};

use crate::connectors::{self, ConnectorDef, FetchError};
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

/// Fetches every enabled connector for the user concurrently, stores the items, and
/// records the run.
pub async fn fetch_all(db: &Db, client: &reqwest::Client, user_id: i64) -> DbResult<FetchReport> {
    let defs = connectors::all();
    let defmap: HashMap<&str, &ConnectorDef> = defs.iter().map(|d| (d.id, d)).collect();
    let futs = connectors::for_user(db, user_id)?
        .into_iter()
        .filter(|uc| uc.enabled)
        .filter_map(|uc| {
            let def = *defmap.get(uc.connector_id.as_str())?;
            Some(async move {
                let fetched = tokio::time::timeout(
                    FETCH_TIMEOUT,
                    connectors::fetch_one(client, def, &uc.config, ITEMS_PER_CONNECTOR),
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

    let outcomes: Vec<_> = results
        .into_iter()
        .map(|(id, fetched)| {
            let result = match fetched.map(|items| db.upsert_items(user_id, &id, &items)) {
                Ok(Ok(n)) => Ok(n),
                Ok(Err(e)) => {
                    tracing::error!(connector = %id, error = %e, "storing items failed");
                    Err(e.to_string())
                }
                Err(e) => {
                    tracing::warn!(connector = %id, error = %e, "fetch failed");
                    Err(e.to_string())
                }
            };
            ConnectorOutcome {
                connector_id: id,
                result,
            }
        })
        .collect();
    tracing::info!(user_id, connectors = outcomes.len(), "fetch run finished");
    let report = FetchReport { outcomes };
    db.record_fetch(user_id, &report.summary())?;
    Ok(report)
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
