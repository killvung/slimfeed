use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, Query, State};
use axum::Json;

use super::dto::{
    ApiToken, Cluster, Clusters, ClustersQuery, Digest, DigestQuery, ErrorBody, FeedItem,
    FeedQuery, FeedXmlQuery, FetchResult, ItemPatch, Rule, RuleCreate,
};
use crate::app::session::ApiUser;
use crate::app::AppState;
use crate::db::{FeedFilter, FeedSort};
use crate::error::ApiError;
use crate::fetcher;

const DEFAULT_LIMIT: usize = 50;
const MAX_LIMIT: usize = 500;
/// Per-user cap on hide rules.
const MAX_RULES: usize = 100;
/// Deepest feed page offset; beyond this the dedupe window would
/// materialize and embed the whole corpus for one page.
const MAX_OFFSET: usize = 5000;

#[utoipa::path(
    get, path = "/api/feed", tag = "feed",
    params(FeedQuery),
    responses(
        (status = 200, description = "Newest first, from enabled connectors only; hidden excluded, cross-source duplicates collapsed", body = Vec<FeedItem>),
        (status = 400, description = "Unknown sort or offset over 5000", body = ErrorBody),
        (status = 401, description = "Not logged in", body = ErrorBody),
    )
)]
pub(super) async fn feed(
    State(st): State<AppState>,
    ApiUser(uid): ApiUser,
    Query(q): Query<FeedQuery>,
) -> Result<Json<Vec<FeedItem>>, ApiError> {
    let sort = match q.sort.as_deref() {
        None | Some("new") => FeedSort::New,
        Some("score") => FeedSort::Score,
        Some("taste") => FeedSort::Taste,
        Some(other) => {
            return Err(ApiError::BadRequest(format!(
                "unknown sort {other:?}; use new, score, or taste"
            )))
        }
    };
    let semantic = match q.mode.as_deref() {
        None => false,
        Some("semantic") => true,
        Some(other) => {
            return Err(ApiError::BadRequest(format!(
                "unknown mode {other:?}; use semantic"
            )))
        }
    };
    let offset = q.offset.unwrap_or(0);
    if offset > MAX_OFFSET {
        return Err(ApiError::BadRequest(format!(
            "offset is capped at {MAX_OFFSET}"
        )));
    }
    let items = st.db.feed_filtered(
        uid,
        &FeedFilter {
            limit: q.limit.unwrap_or(DEFAULT_LIMIT).min(MAX_LIMIT),
            offset,
            query: q.q.filter(|s| !s.trim().is_empty()),
            source: q.source,
            unread_only: q.unread.unwrap_or(false),
            saved_only: q.saved.unwrap_or(false),
            include_hidden: q.include_hidden.unwrap_or(false),
            sort,
            semantic,
            fetched_since: None,
        },
    )?;
    Ok(Json(items.into_iter().map(FeedItem::from).collect()))
}

#[utoipa::path(
    patch, path = "/api/items/{source_id}/{external_id}", tag = "feed",
    params(
        ("source_id" = String, Path, description = "Connector or instance id"),
        ("external_id" = String, Path, description = "Item id within the source"),
    ),
    request_body = ItemPatch,
    responses(
        (status = 200, description = "The updated item", body = FeedItem),
        (status = 401, description = "Not logged in", body = ErrorBody),
        (status = 404, description = "Unknown item", body = ErrorBody),
    )
)]
pub(super) async fn update_item(
    State(st): State<AppState>,
    ApiUser(uid): ApiUser,
    Path((source_id, external_id)): Path<(String, String)>,
    patch: Result<Json<ItemPatch>, JsonRejection>,
) -> Result<Json<FeedItem>, ApiError> {
    let Json(patch) = patch?;
    st.db
        .set_item_state(
            uid,
            &source_id,
            &external_id,
            patch.read,
            patch.saved,
            patch.hidden,
        )?
        .map(|item| Json(FeedItem::from(item)))
        .ok_or(ApiError::NotFound)
}

#[utoipa::path(
    post, path = "/api/fetch", tag = "feed",
    responses(
        (status = 200, description = "Fetches every enabled connector now", body = FetchResult),
        (status = 401, description = "Not logged in", body = ErrorBody),
        (status = 429, description = "Manual fetch cooldown", body = ErrorBody),
    )
)]
pub(super) async fn fetch(
    State(st): State<AppState>,
    ApiUser(uid): ApiUser,
) -> Result<Json<FetchResult>, ApiError> {
    if !st.try_begin_manual_fetch(uid) {
        return Err(ApiError::TooManyRequests(format!(
            "fetch cooldown: wait {}s between manual fetches",
            st.fetch_cooldown_secs
        )));
    }
    let report = fetcher::fetch_all(&st.db, &st.client, &st.fetch_semaphore, uid).await?;
    fetcher::prune(&st.db, st.retention_days);
    Ok(Json(report.into()))
}

#[utoipa::path(
    get, path = "/api/rules", tag = "feed",
    responses(
        (status = 200, body = Vec<Rule>),
        (status = 401, description = "Not logged in", body = ErrorBody),
    )
)]
pub(super) async fn list_rules(
    State(st): State<AppState>,
    ApiUser(uid): ApiUser,
) -> Result<Json<Vec<Rule>>, ApiError> {
    Ok(Json(
        st.db
            .rules_for_user(uid)?
            .into_iter()
            .map(Rule::from)
            .collect(),
    ))
}

#[utoipa::path(
    post, path = "/api/rules", tag = "feed",
    request_body = RuleCreate,
    responses(
        (status = 201, description = "The created rule", body = Rule),
        (status = 400, description = "Invalid pattern or action", body = ErrorBody),
        (status = 401, description = "Not logged in", body = ErrorBody),
    )
)]
pub(super) async fn create_rule(
    State(st): State<AppState>,
    ApiUser(uid): ApiUser,
    body: Result<Json<RuleCreate>, JsonRejection>,
) -> Result<(axum::http::StatusCode, Json<Rule>), ApiError> {
    let Json(body) = body?;
    let pattern = body.pattern.trim();
    if pattern.is_empty() || pattern.chars().count() > 200 {
        return Err(ApiError::BadRequest(
            "pattern must be 1 to 200 characters".into(),
        ));
    }
    if body.action != "hide" {
        return Err(ApiError::BadRequest("only the hide action exists".into()));
    }
    if st.db.rules_for_user(uid)?.len() >= MAX_RULES {
        return Err(ApiError::BadRequest(format!(
            "rule limit reached ({MAX_RULES} per user)"
        )));
    }
    let rule = st.db.create_rule(uid, pattern, &body.action)?;
    Ok((axum::http::StatusCode::CREATED, Json(Rule::from(rule))))
}

#[utoipa::path(
    delete, path = "/api/rules/{id}", tag = "feed",
    params(("id" = i64, Path, description = "Rule id")),
    responses(
        (status = 204, description = "Rule deleted"),
        (status = 401, description = "Not logged in", body = ErrorBody),
        (status = 404, description = "Unknown rule", body = ErrorBody),
    )
)]
pub(super) async fn delete_rule(
    State(st): State<AppState>,
    ApiUser(uid): ApiUser,
    Path(id): Path<i64>,
) -> Result<axum::http::StatusCode, ApiError> {
    if st.db.delete_rule(uid, id)? {
        Ok(axum::http::StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::NotFound)
    }
}

#[utoipa::path(
    get, path = "/api/digest", tag = "feed",
    params(DigestQuery),
    responses(
        (status = 200, description = "Top items from the look-back window", body = Digest),
        (status = 401, description = "Not logged in", body = ErrorBody),
    )
)]
pub(super) async fn digest(
    State(st): State<AppState>,
    ApiUser(uid): ApiUser,
    Query(q): Query<DigestQuery>,
) -> Result<Json<Digest>, ApiError> {
    let hours = q.hours.unwrap_or(24).clamp(0, 24 * 30);
    let now = chrono::Utc::now().timestamp();
    let items = st.db.digest_items(uid, now - hours * 3600, 10)?;
    Ok(Json(Digest {
        generated_at: now,
        items: items.into_iter().map(FeedItem::from).collect(),
    }))
}

#[utoipa::path(
    post, path = "/api/token", tag = "feed",
    responses(
        (status = 201, description = "New API token, shown once", body = ApiToken),
        (status = 401, description = "Not logged in", body = ErrorBody),
    )
)]
pub(super) async fn rotate_token(
    State(st): State<AppState>,
    ApiUser(uid): ApiUser,
) -> Result<(axum::http::StatusCode, Json<ApiToken>), ApiError> {
    let token = crate::auth::rotate_api_token(&st.db, uid)?;
    Ok((axum::http::StatusCode::CREATED, Json(ApiToken { token })))
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Outbound RSS of the user's feed, authenticated by API token so feed
/// readers can subscribe. Token as query (readers cannot set headers) or
/// Bearer.
#[utoipa::path(
    get, path = "/api/feed.xml", tag = "feed",
    params(FeedXmlQuery),
    responses(
        (status = 200, description = "RSS 2.0 feed", content_type = "application/rss+xml", body = String),
        (status = 401, description = "Missing or wrong token", body = ErrorBody),
    )
)]
pub(super) async fn feed_xml(
    State(st): State<AppState>,
    headers: axum::http::HeaderMap,
    Query(q): Query<FeedXmlQuery>,
) -> Result<([(axum::http::HeaderName, &'static str); 1], String), ApiError> {
    let bearer = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::to_string);
    let token = q.token.or(bearer).ok_or(ApiError::Unauthorized)?;
    let uid = crate::auth::user_from_api_token(&st.db, &token)?.ok_or(ApiError::Unauthorized)?;
    let items = st.db.feed_for_user(uid, 50)?;
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<rss version=\"2.0\"><channel><title>slimfeed</title><link>/</link><description>Your slimfeed</description>\n",
    );
    for item in items {
        out.push_str(&format!(
            "<item><title>{}</title><link>{}</link><guid>{}:{}</guid>{}</item>\n",
            xml_escape(&item.title),
            xml_escape(&item.url),
            xml_escape(&item.source_id),
            xml_escape(&item.external_id),
            item.description
                .as_deref()
                .map(|d| format!("<description>{}</description>", xml_escape(d)))
                .unwrap_or_default()
        ));
    }
    out.push_str("</channel></rss>\n");
    Ok((
        [(
            axum::http::header::CONTENT_TYPE,
            "application/rss+xml; charset=utf-8",
        )],
        out,
    ))
}

/// Public front page feed: the `DEFAULT_USER` account's items, no login.
/// 404 when no default user is configured or the account does not exist.
#[utoipa::path(
    get, path = "/api/public/feed", tag = "feed",
    responses(
        (status = 200, description = "The default user's feed", body = Vec<FeedItem>),
        (status = 404, description = "No public feed configured", body = ErrorBody),
    )
)]
pub(super) async fn public_feed(
    State(st): State<AppState>,
) -> Result<Json<Vec<FeedItem>>, ApiError> {
    let Some(username) = &st.default_user else {
        return Err(ApiError::NotFound);
    };
    let Some(uid) = st.db.user_id_by_name(username)? else {
        return Err(ApiError::NotFound);
    };
    let items = st.db.feed_for_user(uid, 50)?;
    Ok(Json(items.into_iter().map(FeedItem::from).collect()))
}

/// Groups of near-duplicate stories by embedding similarity, beyond the
/// exact-URL dedupe in the feed.
#[utoipa::path(
    get, path = "/api/clusters", tag = "feed",
    params(ClustersQuery),
    responses(
        (status = 200, description = "Story clusters of size 2+", body = Clusters),
        (status = 401, description = "Not logged in", body = ErrorBody),
    )
)]
pub(super) async fn clusters(
    State(st): State<AppState>,
    ApiUser(uid): ApiUser,
    Query(q): Query<ClustersQuery>,
) -> Result<Json<Clusters>, ApiError> {
    let hours = q.hours.unwrap_or(72).clamp(0, 24 * 30);
    let since = chrono::Utc::now().timestamp() - hours * 3600;
    let items = st.db.digest_items(uid, since, 200)?;
    let vectors: Vec<_> = items
        .iter()
        .map(|i| {
            crate::embed::embed(&format!(
                "{} {}",
                i.title,
                i.description.as_deref().unwrap_or("")
            ))
        })
        .collect();
    let mut assigned = vec![false; items.len()];
    let mut clusters = Vec::new();
    for i in 0..items.len() {
        if assigned[i] {
            continue;
        }
        let mut group = vec![i];
        assigned[i] = true;
        for j in (i + 1)..items.len() {
            if !assigned[j] && crate::embed::cosine(&vectors[i], &vectors[j]) >= 0.5 {
                assigned[j] = true;
                group.push(j);
            }
        }
        if group.len() > 1 {
            clusters.push(group);
        }
    }
    let mut items: Vec<Option<crate::db::ItemRow>> = items.into_iter().map(Some).collect();
    Ok(Json(Clusters {
        clusters: clusters
            .into_iter()
            .map(|group| Cluster {
                items: group
                    .into_iter()
                    .filter_map(|idx| items[idx].take())
                    .map(FeedItem::from)
                    .collect(),
            })
            .collect(),
    }))
}
