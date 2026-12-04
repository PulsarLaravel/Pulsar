use laravel::auth::{Auth, Authenticatable};
use laravel::container::Inject;
use laravel::inertia::{self, Page};
use laravel::prelude::*;
use serde::Deserialize;

use crate::resource::Registry;
use serde_json::{Map, Value};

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

pub async fn create_form<U: Authenticatable>(
    auth: Auth<U>,
    resources: Inject<Registry<U>>,
    Params(params): Params<ResourceParams>,
) -> laravel::Result<Page> {
    let user = signed_in(&auth).await?;
    let Some(resource) = resources.find(&params.key) else {
        laravel::abort!(404);
    };

    let props = resource.form(&user, None).await?;

    Ok(inertia::render("Panel/ResourceForm", props))
}

pub async fn edit_form<U: Authenticatable>(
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

    let props = resource.form(&user, Some(id)).await?;

    Ok(inertia::render("Panel/ResourceForm", props))
}

pub async fn store<U: Authenticatable>(
    auth: Auth<U>,
    resources: Inject<Registry<U>>,
    Params(params): Params<ResourceParams>,
    Json(values): Json<Map<String, Value>>,
) -> laravel::Result<Redirect> {
    let user = signed_in(&auth).await?;
    let Some(resource) = resources.find(&params.key) else {
        laravel::abort!(404);
    };

    let id = resource.store(&user, values).await?;
    inertia::flash("toast", "Created.")?;

    Ok(Redirect::to(format!(
        "{}/resources/{}/{id}",
        crate::panel_path(),
        params.key
    )))
}

pub async fn update<U: Authenticatable>(
    auth: Auth<U>,
    resources: Inject<Registry<U>>,
    Params(params): Params<RecordParams>,
    Json(values): Json<Map<String, Value>>,
) -> laravel::Result<Redirect> {
    let user = signed_in(&auth).await?;
    let Some(resource) = resources.find(&params.key) else {
        laravel::abort!(404);
    };
    let Ok(id) = params.id.parse::<u64>() else {
        laravel::abort!(404);
    };

    resource.replace(&user, id, values).await?;
    inertia::flash("toast", "Saved.")?;

    Ok(Redirect::to(format!(
        "{}/resources/{}/{id}",
        crate::panel_path(),
        params.key
    )))
}

pub async fn destroy<U: Authenticatable>(
    auth: Auth<U>,
    resources: Inject<Registry<U>>,
    Params(params): Params<RecordParams>,
) -> laravel::Result<Redirect> {
    let user = signed_in(&auth).await?;
    let Some(resource) = resources.find(&params.key) else {
        laravel::abort!(404);
    };
    let Ok(id) = params.id.parse::<u64>() else {
        laravel::abort!(404);
    };

    resource.remove(&user, id).await?;
    inertia::flash("toast", "Deleted.")?;

    Ok(Redirect::to(format!(
        "{}/resources/{}",
        crate::panel_path(),
        params.key
    )))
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
