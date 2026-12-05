use laravel::auth::{Auth, Authenticatable};
use laravel::container::Inject;
use laravel::http::IntoResponse;
use laravel::prelude::*;
use serde_json::json;

use crate::resource::Registry;

const MINIMUM: usize = 2;

#[laravel::query]
pub(crate) struct SearchQuery {
    q: Option<String>,
}

pub(crate) async fn search<U: Authenticatable>(
    auth: Auth<U>,
    resources: Inject<Registry<U>>,
    Query(query): Query<SearchQuery>,
) -> laravel::Result<laravel::http::Response> {
    let user = crate::pages::signed_in(&auth).await?;
    let term = query.q.unwrap_or_default().trim().to_owned();
    let mut groups = Vec::new();
    if term.chars().count() < MINIMUM {
        return Ok(Json(json!({ "query": term, "groups": groups })).into_response());
    }
    for resource in resources.iter() {
        let results = resource.global_search(&user, &term).await?;
        if results.is_empty() {
            continue;
        }
        groups.push(json!({
            "resource": { "key": resource.key(), "label": resource.label() },
            "results": results,
        }));
    }

    Ok(Json(json!({ "query": term, "groups": groups })).into_response())
}
