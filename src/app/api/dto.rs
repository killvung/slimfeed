//! JSON shapes of the `/api` contract. Schema changes must be followed by regenerating
//! `frontend/openapi.json` (`tests/openapi.rs` fails otherwise).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::{IntoParams, ToSchema};

#[derive(Debug, Serialize, ToSchema)]
pub struct ErrorBody {
    pub error: String,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct Credentials {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Me {
    pub username: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Connector {
    pub connector_id: String,
    pub name: String,
    pub category: String,
    pub engine: String,
    pub description: String,
    pub enabled: bool,
    #[schema(value_type = Object)]
    pub config: Value,
}

/// Fields left out are unchanged.
#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct ConnectorPatch {
    pub enabled: Option<bool>,
    #[schema(value_type = Option<Object>)]
    pub config: Option<Value>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FeedItem {
    pub source_id: String,
    pub external_id: String,
    pub title: String,
    /// Only set for `http(s)` URLs.
    #[schema(required = true)]
    pub url: Option<String>,
    #[schema(required = true)]
    pub author: Option<String>,
    #[schema(required = true)]
    pub body: Option<String>,
    #[schema(required = true)]
    pub published_at: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct FeedQuery {
    /// Defaults to 50, capped at 500.
    pub limit: Option<usize>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ConnectorFetch {
    pub connector_id: String,
    /// Items stored; `null` when the connector failed.
    #[schema(required = true)]
    pub inserted: Option<usize>,
    #[schema(required = true)]
    pub error: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FetchResult {
    pub results: Vec<ConnectorFetch>,
    /// The same text stored in the fetch history, e.g. `hackernews:20 reddit:ERROR HTTP 403`.
    pub summary: String,
}
