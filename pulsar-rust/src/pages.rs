use laravel::auth::{Auth, Authenticatable};
use laravel::container::Inject;
use laravel::inertia::{self, Page};
use laravel::prelude::*;
use serde::Deserialize;

use std::collections::HashMap;
use std::convert::Infallible;

use laravel::axum::extract::FromRequestParts;
use laravel::axum::http::request::Parts;

use crate::breadcrumbs;
use crate::live::{self, Live};
use crate::relations::{RelationParams, Via, page_number};
use crate::resource::Registry;
use serde_json::{Map, Value, json};

#[derive(Deserialize)]
pub struct ResourceParams {
    key: String,
}

#[derive(Deserialize)]
pub struct RecordParams {
    key: String,
    id: String,
}

#[derive(Deserialize)]
pub struct ActionParams {
    key: String,
    action: String,
}

#[derive(Deserialize)]
pub struct LensParams {
    key: String,
    lens: String,
}

/// The query string's params, read by [`first_values`].
pub(crate) struct QueryParams(pub(crate) HashMap<String, String>);

impl<S: Send + Sync> FromRequestParts<S> for QueryParams {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Infallible> {
        Ok(Self(first_values(parts.uri.query())))
    }
}

/// The request's query string params, read by [`first_values`].
pub(crate) fn query_params(request: &Request) -> HashMap<String, String> {
    first_values(request.uri().query())
}

/// Reads a query string into its params. A repeated param keeps its first
/// value, as Go's `url.Values.Get` reads it, so both backends answer the same
/// URL alike.
fn first_values(query: Option<&str>) -> HashMap<String, String> {
    let mut params = HashMap::new();
    for (name, value) in form_urlencoded::parse(query.unwrap_or_default().as_bytes()).into_owned() {
        params.entry(name).or_insert(value);
    }

    params
}

fn page_and_search(params: &HashMap<String, String>) -> (u64, String) {
    let page = params
        .get("page")
        .map(String::as_str)
        .and_then(page_number)
        .unwrap_or(1);

    (page, params.get("search").cloned().unwrap_or_default())
}

pub async fn index<U: Authenticatable>(
    auth: Auth<U>,
    resources: Inject<Registry<U>>,
    live: Inject<Live>,
    Params(params): Params<ResourceParams>,
    request: Request,
) -> laravel::Result<Page> {
    let user = signed_in(&auth).await?;
    let Some(resource) = resources.find(&params.key) else {
        laravel::abort!(404);
    };
    let query = query_params(&request);
    let (page, search) = page_and_search(&query);

    let mut value = resource.index(&user, &search, page, &query).await?;
    value["breadcrumbs"] = json!([breadcrumbs::current(resource.label())]);
    let mut props = live::props_of(value);
    if live.on() && resource.live() {
        live::mark(
            &mut props,
            &live::channel_of(resource.key()),
            &["rows", "pagination"],
        );
    }

    Ok(inertia::render("Panel/ResourceIndex", props))
}

pub async fn lens<U: Authenticatable>(
    auth: Auth<U>,
    resources: Inject<Registry<U>>,
    live: Inject<Live>,
    Params(params): Params<LensParams>,
    request: Request,
) -> laravel::Result<Page> {
    let user = signed_in(&auth).await?;
    let Some(resource) = resources.find(&params.key) else {
        laravel::abort!(404);
    };
    let query = query_params(&request);
    let (page, search) = page_and_search(&query);

    let Some(mut value) = resource
        .lens(&user, &params.lens, &search, page, &query)
        .await?
    else {
        laravel::abort!(404);
    };
    let label = value["lens"]["label"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    value["breadcrumbs"] = json!([
        breadcrumbs::index_crumb(resource.as_ref(), &user).await?,
        breadcrumbs::current(&label),
    ]);
    let mut props = live::props_of(value);
    if live.on() && resource.live() {
        live::mark(
            &mut props,
            &live::channel_of(resource.key()),
            &["rows", "pagination"],
        );
    }

    Ok(inertia::render("Panel/Lens", props))
}

pub async fn show<U: Authenticatable>(
    auth: Auth<U>,
    resources: Inject<Registry<U>>,
    live: Inject<Live>,
    Params(params): Params<RecordParams>,
    request: Request,
) -> laravel::Result<Page> {
    let user = signed_in(&auth).await?;
    let Some(resource) = resources.find(&params.key) else {
        laravel::abort!(404);
    };
    let Ok(id) = params.id.parse::<u64>() else {
        laravel::abort!(404);
    };

    let (mut props, crumb) = resource
        .show(&user, id, RelationParams::new(query_params(&request)))
        .await?;
    props.insert(
        "breadcrumbs",
        breadcrumbs::detail(&resources, resource.clone(), &user, id, crumb).await?,
    );
    if live.on() && resource.live() {
        live::mark(&mut props, &live::channel_of(resource.key()), &["record"]);
    }
    if live.on() {
        for (attribute, related) in resource.relation_keys() {
            let Some(target) = resources.find(related) else {
                continue;
            };
            if !target.live() {
                continue;
            }
            live::mark(
                &mut props,
                &live::channel_of(related),
                &[&format!("relations.{attribute}")],
            );
        }
    }

    Ok(inertia::render("Panel/ResourceDetail", props))
}

pub async fn create_form<U: Authenticatable>(
    auth: Auth<U>,
    resources: Inject<Registry<U>>,
    Params(params): Params<ResourceParams>,
    QueryParams(mut query): QueryParams,
) -> laravel::Result<Page> {
    let user = signed_in(&auth).await?;
    let Some(resource) = resources.find(&params.key) else {
        laravel::abort!(404);
    };
    let via = query
        .remove("via")
        .zip(query.remove("via_id").and_then(|id| id.parse::<u64>().ok()))
        .map(|(key, id)| Via { key, id });

    let (mut props, _) = resource.form(&user, None, via.clone()).await?;
    props["breadcrumbs"] =
        json!(breadcrumbs::create(&resources, resource, &user, via.as_ref()).await?);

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

    let (mut props, crumb) = resource.form(&user, Some(id), None).await?;
    props["breadcrumbs"] = json!(breadcrumbs::edit(&resources, resource, &user, id, crumb).await?);

    Ok(inertia::render("Panel/ResourceForm", props))
}

pub async fn store<U: Authenticatable>(
    auth: Auth<U>,
    resources: Inject<Registry<U>>,
    Params(params): Params<ResourceParams>,
    QueryParams(query): QueryParams,
    Json(values): Json<Map<String, Value>>,
) -> laravel::Result<Redirect> {
    let user = signed_in(&auth).await?;
    let Some(resource) = resources.find(&params.key) else {
        laravel::abort!(404);
    };

    let id = resource.store(&user, values).await?;
    inertia::flash("toast", "Created.")?;
    if let Some(target) = query
        .get("return")
        .map(String::as_str)
        .and_then(breadcrumbs::return_path)
    {
        return Ok(Redirect::to(target.to_owned()));
    }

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

pub(crate) async fn signed_in<U: Authenticatable>(auth: &Auth<U>) -> laravel::Result<U> {
    let Some(user) = auth.user().await? else {
        laravel::abort!(403);
    };

    Ok(user)
}

pub async fn run_action<U: Authenticatable>(
    auth: Auth<U>,
    resources: Inject<Registry<U>>,
    Params(params): Params<ActionParams>,
    Json(body): Json<Map<String, Value>>,
) -> laravel::Result<Redirect> {
    let user = signed_in(&auth).await?;
    let Some(resource) = resources.find(&params.key) else {
        laravel::abort!(404);
    };
    let Some(toast) = resource.run_action(&user, &params.action, body).await? else {
        laravel::abort!(404);
    };
    inertia::flash("toast", toast)?;

    Ok(Redirect::back())
}
