use std::collections::HashMap;
use std::time::Duration;

use futures::future::join_all;

use crate::connectors::{self, ConnectorDef, FetchError};
use crate::db::{Db, DbResult};

const FETCH_TIMEOUT: Duration = Duration::from_secs(20);
const ITEMS_PER_CONNECTOR: usize = 20;

/// Fetches every enabled connector for the user concurrently, stores the items, and
/// records the run. Returns a summary like `hackernews:20 reddit:ERROR HTTP 403`.
pub async fn fetch_all(db: &Db, client: &reqwest::Client, user_id: i64) -> DbResult<String> {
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
    let results = join_all(futs).await;

    let mut parts = vec![];
    for (id, fetched) in results {
        match fetched.map(|items| db.upsert_items(user_id, &id, &items)) {
            Ok(Ok(n)) => parts.push(format!("{id}:{n}")),
            Ok(Err(e)) => {
                tracing::error!(connector = %id, error = %e, "storing items failed");
                parts.push(format!("{id}:ERROR {e}"));
            }
            Err(e) => {
                tracing::warn!(connector = %id, error = %e, "fetch failed");
                parts.push(format!("{id}:ERROR {e}"));
            }
        }
    }
    tracing::info!(user_id, connectors = parts.len(), "fetch run finished");
    let summary = if parts.is_empty() {
        "no connectors enabled".to_string()
    } else {
        parts.join(" ")
    };
    db.record_fetch(user_id, &summary)?;
    Ok(summary)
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
