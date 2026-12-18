use laravel::auth::{Auth, Authenticatable};
use laravel::container::Inject;
use laravel::http::IntoResponse;
use laravel::prelude::*;
use serde_json::json;

use crate::pages::QueryParams;
use crate::resource::Registry;

const MINIMUM: usize = 2;

pub(crate) async fn search<U: Authenticatable>(
    auth: Auth<U>,
    resources: Inject<Registry<U>>,
    QueryParams(query): QueryParams,
) -> laravel::Result<laravel::http::Response> {
    let user = crate::pages::signed_in(&auth).await?;
    let term = query.get("q").map_or("", |term| term.trim()).to_owned();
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
