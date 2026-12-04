use laravel::auth::{Auth, Authenticatable};
use laravel::container::Inject;
use laravel::inertia::{self, Page};
use laravel::prelude::*;
use serde::Deserialize;

use crate::resource::Registry;

#[derive(Deserialize)]
pub struct ResourceParams {
    key: String,
}

#[derive(Deserialize)]
pub struct RecordParams {
    key: String,
    id: String,
}

#[laravel::query]
pub struct IndexQuery {
    search: Option<String>,
    page: Option<String>,
}

pub async fn index<U: Authenticatable>(
    auth: Auth<U>,
    resources: Inject<Registry<U>>,
    Params(params): Params<ResourceParams>,
    Query(query): Query<IndexQuery>,
) -> laravel::Result<Page> {
    let user = signed_in(&auth).await?;
    let Some(resource) = resources.find(&params.key) else {
        laravel::abort!(404);
    };
    let page = query.page.as_deref().and_then(page_number).unwrap_or(1);
    let search = query.search.unwrap_or_default();

    let props = resource.index(&user, &search, page).await?;

    Ok(inertia::render("Panel/ResourceIndex", props))
}

pub async fn show<U: Authenticatable>(
    auth: Auth<U>,
    resources: Inject<Registry<U>>,
    Params(params): Params<RecordParams>,
) -> laravel::Result<Page> {
    let user = signed_in(&auth).await?;
    let Some(resource) = resources.find(&params.key) else {
        laravel::abort!(404);
    };
    let Ok(id) = params.id.parse::<u64>() else {
        laravel::abort!(404);
    };

    let props = resource.show(&user, id).await?;

    Ok(inertia::render("Panel/ResourceDetail", props))
}

async fn signed_in<U: Authenticatable>(auth: &Auth<U>) -> laravel::Result<U> {
    let Some(user) = auth.user().await? else {
        laravel::abort!(403);
    };

    Ok(user)
}

fn page_number(text: &str) -> Option<u64> {
    text.parse::<u64>().ok().filter(|page| *page >= 1)
}
