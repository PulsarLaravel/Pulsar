use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::marker::PhantomData;
use std::pin::Pin;
use std::sync::Arc;

use laravel::auth::{Access, Authenticatable};
use laravel::db::{Builder, Values};
use laravel::model::{Changes, ComparableTo, Created, Deleted, Model, Updated};
use laravel::validation::InvalidInput;
use serde_json::{Map, Value, json};

use crate::action::{Action, ActionInput, Failure, MAX_ACTION_RECORDS, summary};
use crate::breadcrumbs::RecordCrumb;
use crate::field::{Field, SelectOption, View, searchable_condition, searches};
use crate::filter::{Filter, valid_filter_key};
use crate::lens::Lens;
use crate::relations::{RelationParams, RelationQuery, Via, morph_type_error, related_value};
use crate::sorting::{ListSort, Order, default_sort, missing_order_column, sort_of, sorted};
use crate::spreadsheet::Cell;
use crate::tools::{ToolKind, ToolOutcome, ToolSpec};

mod tools;

use laravel::inertia::{self, Props};
pub(crate) use tools::call as tool_call;

type RelatedValues = std::collections::HashMap<String, std::collections::HashMap<u64, Value>>;

pub(crate) struct Link {
    pub hide: &'static str,
    /// Columns that hold the same value on every row of the card: the foreign
    /// key, or a morph card's type and id columns.
    pub same_on_every_row: Vec<&'static str>,
    pub conditions: Vec<laravel::db::Condition>,
    pub creatable: bool,
}

pub const PAGE_SIZE: u64 = 25;

pub const RELATION_PAGE_SIZE: u64 = 10;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub trait Resource: Send + Sync + 'static {
    type Model: Model;
    type User: Authenticatable;

    const KEY: &'static str;
    const LABEL: &'static str;
    const NAME: &'static str;
    const GLOBALLY_SEARCHABLE: bool = true;
    const GROUP: Option<&'static str> = None;
    const ICON: Option<&'static str> = None;
    const ADMIN: bool = false;
    const LIVE: bool = true;

    fn fields() -> Vec<Field<Self::Model, Self::User>>;

    fn filters() -> Vec<Filter<Self::Model, Self::User>> {
        Vec::new()
    }

    fn lenses() -> Vec<Lens<Self::Model, Self::User>> {
        Vec::new()
    }

    fn actions() -> Vec<Action<Self::Model, Self::User>> {
        Vec::new()
    }

    /// The default order of the resource's index, relation cards, export, list
    /// tool and global search. With none, newest first.
    fn order_by() -> Vec<Order<Self::Model>> {
        Vec::new()
    }

    fn query() -> Builder<Self::Model>;

    fn record_id(record: &Self::Model) -> u64;

    fn title(record: &Self::Model) -> String {
        format!("{} #{}", Self::NAME, Self::record_id(record))
    }

    fn scope(
        _user: &Self::User,
        query: Builder<Self::Model>,
    ) -> impl Future<Output = laravel::Result<Builder<Self::Model>>> + Send {
        async move { Ok(query) }
    }

    fn defaults(
        _user: &Self::User,
        values: Values,
    ) -> impl Future<Output = laravel::Result<Values>> + Send {
        async move { Ok(values) }
    }

    fn view_any(user: &Self::User) -> impl Future<Output = laravel::Result<Access>> + Send;

    fn create(user: &Self::User) -> impl Future<Output = laravel::Result<Access>> + Send;

    fn view(
        user: &Self::User,
        model: &Self::Model,
    ) -> impl Future<Output = laravel::Result<Access>> + Send;

    fn update(
        user: &Self::User,
        model: &Self::Model,
    ) -> impl Future<Output = laravel::Result<Access>> + Send;

    fn delete(
        user: &Self::User,
        model: &Self::Model,
    ) -> impl Future<Output = laravel::Result<Access>> + Send;
}

pub type Sheet = (Vec<String>, Vec<Vec<Cell>>);

pub trait ErasedResource<U>: Send + Sync {
    fn key(&self) -> &'static str;

    fn label(&self) -> &'static str;

    fn group(&self) -> Option<&'static str>;

    fn icon(&self) -> Option<&'static str>;

    fn admin(&self) -> bool;

    fn live(&self) -> bool;

    fn listen(&self, events: &mut laravel::event::Dispatcher);

    fn relation_keys(&self) -> Vec<(&'static str, &'static str)>;

    fn action_list(&self) -> Vec<(&'static str, &'static str)>;

    fn validate(&self) -> Result<(), String>;

    fn check_relations(&self, keys: &[&'static str]) -> Result<(), String>;

    fn navigable<'a>(&'a self, user: &'a U) -> BoxFuture<'a, laravel::Result<bool>>;

    fn index<'a>(
        &'a self,
        user: &'a U,
        search: &'a str,
        page: u64,
        params: &'a HashMap<String, String>,
    ) -> BoxFuture<'a, laravel::Result<Value>>;

    fn lens<'a>(
        &'a self,
        user: &'a U,
        key: &'a str,
        search: &'a str,
        page: u64,
        params: &'a HashMap<String, String>,
    ) -> BoxFuture<'a, laravel::Result<Option<Value>>>;

    fn show<'a>(
        &'a self,
        user: &'a U,
        id: u64,
        params: RelationParams,
    ) -> BoxFuture<'a, laravel::Result<(Props, RecordCrumb)>>;

    fn parent_key(&self) -> Option<&'static str>;

    fn load_crumb<'a>(
        &'a self,
        user: &'a U,
        id: u64,
    ) -> BoxFuture<'a, laravel::Result<Option<RecordCrumb>>>;

    fn form<'a>(
        &'a self,
        user: &'a U,
        record: Option<u64>,
        via: Option<Via>,
    ) -> BoxFuture<'a, laravel::Result<(Value, RecordCrumb)>>;

    fn store<'a>(
        &'a self,
        user: &'a U,
        values: Map<String, Value>,
    ) -> BoxFuture<'a, laravel::Result<u64>>;

    fn replace<'a>(
        &'a self,
        user: &'a U,
        id: u64,
        values: Map<String, Value>,
    ) -> BoxFuture<'a, laravel::Result<()>>;

    fn remove<'a>(&'a self, user: &'a U, id: u64) -> BoxFuture<'a, laravel::Result<()>>;

    fn upload_rules<'a>(
        &'a self,
        user: &'a U,
        attribute: &'a str,
    ) -> BoxFuture<'a, laravel::Result<Option<crate::media::UploadRules>>>;

    fn action_upload_rules<'a>(
        &'a self,
        user: &'a U,
        action: &'a str,
        attribute: &'a str,
    ) -> BoxFuture<'a, laravel::Result<Option<crate::media::UploadRules>>>;

    fn serve_media<'a>(
        &'a self,
        user: &'a U,
        id: u64,
        media: i64,
        conversion: String,
    ) -> BoxFuture<'a, laravel::Result<laravel::http::Response>>;

    fn run_action<'a>(
        &'a self,
        user: &'a U,
        key: &'a str,
        body: Map<String, Value>,
    ) -> BoxFuture<'a, laravel::Result<Option<String>>>;

    fn export_rows<'a>(
        &'a self,
        user: &'a U,
        search: &'a str,
        params: &'a HashMap<String, String>,
        format: &'a str,
    ) -> BoxFuture<'a, laravel::Result<Sheet>>;

    fn singular_label(&self) -> &'static str;

    fn tools(&self) -> Vec<ToolSpec>;

    fn record_title<'a>(
        &'a self,
        user: &'a U,
        id: u64,
    ) -> BoxFuture<'a, laravel::Result<Option<String>>>;

    fn global_search<'a>(
        &'a self,
        user: &'a U,
        term: &'a str,
    ) -> BoxFuture<'a, laravel::Result<Vec<Value>>>;

    fn tool_listed<'a>(
        &'a self,
        user: &'a U,
        kind: &'a ToolKind,
    ) -> BoxFuture<'a, laravel::Result<bool>>;

    fn tool_schema<'a>(
        &'a self,
        user: &'a U,
        kind: &'a ToolKind,
        singular: &'a (dyn Fn(&str) -> String + Sync),
    ) -> BoxFuture<'a, laravel::Result<Value>>;

    fn tool_call<'a>(
        &'a self,
        user: &'a U,
        kind: &'a ToolKind,
        arguments: Map<String, Value>,
    ) -> BoxFuture<'a, laravel::Result<ToolOutcome>>;

    fn import_rows<'a>(
        &'a self,
        user: &'a U,
        headers: Vec<String>,
        rows: Vec<Vec<Cell>>,
        format: &'a str,
    ) -> BoxFuture<'a, laravel::Result<Result<usize, Vec<String>>>>;
}

pub struct Erased<R>(PhantomData<fn() -> R>);

impl<R: Resource> Default for Erased<R> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<R: Resource> ErasedResource<R::User> for Erased<R>
where
    u64: ComparableTo<<R::Model as Model>::Key>,
{
    fn key(&self) -> &'static str {
        R::KEY
    }

    fn label(&self) -> &'static str {
        R::LABEL
    }

    fn group(&self) -> Option<&'static str> {
        R::GROUP
    }

    fn icon(&self) -> Option<&'static str> {
        R::ICON
    }

    fn admin(&self) -> bool {
        R::ADMIN
    }

    fn live(&self) -> bool {
        R::LIVE
    }

    fn listen(&self, events: &mut laravel::event::Dispatcher) {
        crate::live::listen::<R>(events);
    }

    fn relation_keys(&self) -> Vec<(&'static str, &'static str)> {
        R::fields()
            .iter()
            .filter_map(|field| {
                field
                    .children()
                    .map(|children| (field.attribute, children.key))
            })
            .collect()
    }

    fn action_list(&self) -> Vec<(&'static str, &'static str)> {
        R::actions()
            .iter()
            .map(|action| (action.key, action.label))
            .collect()
    }

    fn validate(&self) -> Result<(), String> {
        if !valid_key(R::KEY) {
            return Err(format!(
                "panel: resource key {:?} must start with a lowercase letter and use only lowercase letters, digits and dashes",
                R::KEY
            ));
        }

        validate_id::<R::Model>(R::KEY)?;
        validate_parents::<R>()?;
        validate_translatable::<R>()?;
        validate_order::<R>()?;
        validate_filters::<R>()?;
        validate_lenses::<R>()?;

        validate_actions::<R>()
    }

    fn check_relations(&self, keys: &[&'static str]) -> Result<(), String> {
        for field in R::fields() {
            if let Some(error) = field
                .children()
                .and_then(|children| (children.check)(R::KEY, field.attribute))
            {
                return Err(error);
            }
            let Some(morph) = field.morph() else {
                continue;
            };
            if let Some(target) = morph
                .targets
                .iter()
                .find(|target| !keys.contains(&target.relation.key))
            {
                return Err(morph_type_error(R::KEY, target.value, target.relation.key));
            }
        }

        Ok(())
    }

    fn navigable<'a>(&'a self, user: &'a R::User) -> BoxFuture<'a, laravel::Result<bool>> {
        Box::pin(async move { Ok(R::view_any(user).await?.allowed()) })
    }

    fn index<'a>(
        &'a self,
        user: &'a R::User,
        search: &'a str,
        page: u64,
        params: &'a HashMap<String, String>,
    ) -> BoxFuture<'a, laravel::Result<Value>> {
        Box::pin(list_page::<R>(user, search, page, params, None))
    }

    fn lens<'a>(
        &'a self,
        user: &'a R::User,
        key: &'a str,
        search: &'a str,
        page: u64,
        params: &'a HashMap<String, String>,
    ) -> BoxFuture<'a, laravel::Result<Option<Value>>> {
        Box::pin(lens_page::<R>(user, key, search, page, params))
    }

    fn show<'a>(
        &'a self,
        user: &'a R::User,
        id: u64,
        params: RelationParams,
    ) -> BoxFuture<'a, laravel::Result<(Props, RecordCrumb)>> {
        Box::pin(show_record::<R>(user, id, params))
    }

    fn parent_key(&self) -> Option<&'static str> {
        R::fields()
            .iter()
            .find(|field| field.is_parent())
            .and_then(|field| field.relation().map(|relation| relation.key))
    }

    fn load_crumb<'a>(
        &'a self,
        user: &'a R::User,
        id: u64,
    ) -> BoxFuture<'a, laravel::Result<Option<RecordCrumb>>> {
        Box::pin(async move {
            let Some(record) = R::scope(user, R::query())
                .await?
                .filter(<R::Model as Model>::META.key.eq(id))
                .first()
                .await?
            else {
                return Ok(None);
            };
            if !R::view(user, &record).await?.allowed() {
                return Ok(None);
            }

            Ok(Some(crumb_of::<R>(&record)))
        })
    }

    fn export_rows<'a>(
        &'a self,
        user: &'a R::User,
        search: &'a str,
        params: &'a HashMap<String, String>,
        format: &'a str,
    ) -> BoxFuture<'a, laravel::Result<Sheet>> {
        Box::pin(export_rows::<R>(user, search, params, format))
    }

    fn singular_label(&self) -> &'static str {
        R::NAME
    }

    fn tools(&self) -> Vec<ToolSpec> {
        tools::specs::<R>()
    }

    fn global_search<'a>(
        &'a self,
        user: &'a R::User,
        term: &'a str,
    ) -> BoxFuture<'a, laravel::Result<Vec<Value>>> {
        Box::pin(global_search::<R>(user, term))
    }

    fn record_title<'a>(
        &'a self,
        user: &'a R::User,
        id: u64,
    ) -> BoxFuture<'a, laravel::Result<Option<String>>> {
        Box::pin(async move {
            let Ok(record) = find_scoped::<R>(user, id).await else {
                return Ok(None);
            };
            if !R::view(user, &record).await?.allowed() {
                return Ok(None);
            }

            Ok(Some(R::title(&record)))
        })
    }

    fn tool_listed<'a>(
        &'a self,
        user: &'a R::User,
        kind: &'a ToolKind,
    ) -> BoxFuture<'a, laravel::Result<bool>> {
        Box::pin(tools::listed::<R>(user, kind))
    }

    fn tool_schema<'a>(
        &'a self,
        user: &'a R::User,
        kind: &'a ToolKind,
        singular: &'a (dyn Fn(&str) -> String + Sync),
    ) -> BoxFuture<'a, laravel::Result<Value>> {
        Box::pin(tools::schema::<R>(user, kind, singular))
    }

    fn tool_call<'a>(
        &'a self,
        user: &'a R::User,
        kind: &'a ToolKind,
        arguments: Map<String, Value>,
    ) -> BoxFuture<'a, laravel::Result<ToolOutcome>> {
        Box::pin(tools::call::<R>(user, kind, arguments))
    }

    fn import_rows<'a>(
        &'a self,
        user: &'a R::User,
        headers: Vec<String>,
        rows: Vec<Vec<Cell>>,
        format: &'a str,
    ) -> BoxFuture<'a, laravel::Result<Result<usize, Vec<String>>>> {
        Box::pin(import_rows::<R>(user, headers, rows, format))
    }

    fn upload_rules<'a>(
        &'a self,
        user: &'a R::User,
        attribute: &'a str,
    ) -> BoxFuture<'a, laravel::Result<Option<crate::media::UploadRules>>> {
        Box::pin(async move {
            if !R::view_any(user).await?.allowed() {
                return Ok(None);
            }

            Ok(crate::media::upload_rules(&R::fields(), attribute))
        })
    }

    fn action_upload_rules<'a>(
        &'a self,
        user: &'a R::User,
        action: &'a str,
        attribute: &'a str,
    ) -> BoxFuture<'a, laravel::Result<Option<crate::media::UploadRules>>> {
        Box::pin(async move {
            if !R::view_any(user).await?.allowed() {
                return Ok(None);
            }
            let Some(action) = R::actions().into_iter().find(|listed| listed.key == action) else {
                return Ok(None);
            };
            if !crate::action_allowed(user, R::KEY, action.key).await? {
                return Ok(None);
            }

            Ok(crate::media::upload_rules(&action.fields, attribute))
        })
    }

    fn serve_media<'a>(
        &'a self,
        user: &'a R::User,
        id: u64,
        media: i64,
        conversion: String,
    ) -> BoxFuture<'a, laravel::Result<laravel::http::Response>> {
        Box::pin(async move {
            let record = find_scoped::<R>(user, id).await?;
            R::view(user, &record).await?.authorize()?;

            crate::media::open(&R::fields(), user, &record, media, &conversion).await
        })
    }

    fn form<'a>(
        &'a self,
        user: &'a R::User,
        record: Option<u64>,
        via: Option<Via>,
    ) -> BoxFuture<'a, laravel::Result<(Value, RecordCrumb)>> {
        Box::pin(form_props::<R>(user, record, via))
    }

    fn store<'a>(
        &'a self,
        user: &'a R::User,
        values: Map<String, Value>,
    ) -> BoxFuture<'a, laravel::Result<u64>> {
        Box::pin(store_record::<R>(user, values))
    }

    fn replace<'a>(
        &'a self,
        user: &'a R::User,
        id: u64,
        values: Map<String, Value>,
    ) -> BoxFuture<'a, laravel::Result<()>> {
        Box::pin(update::<R>(user, id, values))
    }

    fn remove<'a>(&'a self, user: &'a R::User, id: u64) -> BoxFuture<'a, laravel::Result<()>> {
        Box::pin(destroy::<R>(user, id))
    }

    fn run_action<'a>(
        &'a self,
        user: &'a R::User,
        key: &'a str,
        body: Map<String, Value>,
    ) -> BoxFuture<'a, laravel::Result<Option<String>>> {
        Box::pin(run_action::<R>(user, key, body))
    }
}

#[derive(Clone)]
pub struct Registry<U> {
    resources: Arc<Vec<Arc<dyn ErasedResource<U>>>>,
}

impl<U> Registry<U> {
    pub fn new(resources: Vec<Arc<dyn ErasedResource<U>>>) -> Self {
        Self {
            resources: Arc::new(resources),
        }
    }

    pub fn find(&self, key: &str) -> Option<Arc<dyn ErasedResource<U>>> {
        self.resources
            .iter()
            .find(|resource| resource.key() == key)
            .cloned()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Arc<dyn ErasedResource<U>>> {
        self.resources.iter()
    }
}

pub fn valid_key(key: &str) -> bool {
    let mut characters = key.chars();
    let starts_well = characters
        .next()
        .is_some_and(|first| first.is_ascii_lowercase());

    starts_well
        && characters.all(|character| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-'
        })
}

fn filter_list<R: Resource>(fields: &[Field<R::Model, R::User>]) -> Vec<Filter<R::Model, R::User>> {
    fields
        .iter()
        .filter_map(Field::filter)
        .chain(R::filters())
        .collect()
}

fn validate_filters<R: Resource>() -> Result<(), String> {
    let fields = R::fields();
    if let Some(field) = fields
        .iter()
        .find(|field| field.is_filterable() && field.filter_kind().is_none())
    {
        return Err(format!(
            "panel: field {:?} on {:?} can't be filtered",
            field.attribute,
            R::KEY
        ));
    }
    let mut seen = HashSet::new();
    for filter in filter_list::<R>(&fields) {
        if !valid_filter_key(filter.key) {
            return Err(format!(
                "panel: filter key {:?} on {:?} must start with a lowercase letter and use only lowercase letters, digits and underscores",
                filter.key,
                R::KEY
            ));
        }
        if !seen.insert(filter.key) {
            return Err(format!(
                "panel: two filters on {:?} use the key {:?}",
                R::KEY,
                filter.key
            ));
        }
    }

    Ok(())
}

async fn filtered<R: Resource>(
    user: &R::User,
    fields: &[Field<R::Model, R::User>],
    mut query: Builder<R::Model>,
    params: &HashMap<String, String>,
) -> laravel::Result<(Builder<R::Model>, Vec<Value>)> {
    let mut descriptors = Vec::new();
    for filter in filter_list::<R>(fields) {
        let mut descriptor =
            json!({ "key": filter.key, "label": filter.label, "kind": filter.kind });
        let options = match &filter.options {
            Some(lookup) => lookup(user).await?,
            None => Vec::new(),
        };
        if filter.options.is_some() {
            descriptor["options"] = options
                .iter()
                .map(|option| json!({ "value": option.value, "label": option.label }))
                .collect();
        }
        let (input, value) = filter.read(params, &options);
        if !value.is_null() {
            query = (filter.apply)(user, query, &input);
        }
        descriptor["value"] = value;
        descriptors.push(descriptor);
    }

    Ok((query, descriptors))
}

fn validate_id<M: Model>(key: &str) -> Result<(), String> {
    match M::META.columns.iter().any(|column| column.name == "id") {
        true => Ok(()),
        false => Err(format!("panel: {key:?} needs an id column")),
    }
}

fn validate_order<R: Resource>() -> Result<(), String> {
    match missing_order_column(&R::order_by()) {
        Some(column) => Err(format!(
            "panel: {:?} orders by {column:?}, which isn't a column",
            R::KEY
        )),
        None => Ok(()),
    }
}

fn validate_lenses<R: Resource>() -> Result<(), String> {
    let mut seen = HashSet::new();
    for lens in R::lenses() {
        if !valid_key(lens.key) {
            return Err(format!(
                "panel: lens key {:?} on {:?} must start with a lowercase letter and use only lowercase letters, digits and dashes",
                lens.key,
                R::KEY
            ));
        }
        if !seen.insert(lens.key) {
            return Err(format!(
                "panel: two lenses on {:?} use the key {:?}",
                R::KEY,
                lens.key
            ));
        }
        if let Some(column) = missing_order_column(&lens.orders) {
            return Err(format!(
                "panel: lens {:?} on {:?} orders by {column:?}, which isn't a column",
                lens.key,
                R::KEY
            ));
        }
    }

    Ok(())
}

fn lens_links<R: Resource>() -> Vec<Value> {
    R::lenses()
        .iter()
        .map(|lens| {
            json!({
                "key": lens.key,
                "label": lens.label,
                "href": format!("{}/resources/{}/lenses/{}", crate::panel_path(), R::KEY, lens.key),
            })
        })
        .collect()
}

async fn lens_page<R: Resource>(
    user: &R::User,
    key: &str,
    search: &str,
    page: u64,
    params: &HashMap<String, String>,
) -> laravel::Result<Option<Value>> {
    let Some(lens) = R::lenses().into_iter().find(|lens| lens.key == key) else {
        return Ok(None);
    };
    let descriptor = json!({ "key": lens.key, "label": lens.label });
    let mut props = list_page::<R>(user, search, page, params, Some(lens)).await?;
    props["lens"] = descriptor;

    Ok(Some(props))
}

fn requested_sort<M: Model, U>(
    fields: &[Field<M, U>],
    params: &HashMap<String, String>,
    defaults: Vec<Order<M>>,
) -> ListSort<M> {
    sort_of(
        fields,
        params.get("sort").map(String::as_str),
        params.get("direction").map(String::as_str),
        defaults,
    )
}

async fn list_page<R: Resource>(
    user: &R::User,
    search: &str,
    page: u64,
    params: &HashMap<String, String>,
    lens: Option<Lens<R::Model, R::User>>,
) -> laravel::Result<Value> {
    R::view_any(user).await?.authorize()?;

    let fields = R::fields();
    let mut query = R::scope(user, R::query()).await?;
    let mut shown = None;
    let mut defaults = R::order_by();
    let is_lens = lens.is_some();
    if let Some(lens) = lens {
        query = (lens.query)(user, query);
        shown = lens.fields;
        if !lens.orders.is_empty() {
            defaults = lens.orders;
        }
    }
    let shown = shown.unwrap_or_else(R::fields);
    let sort = requested_sort(&shown, params, defaults);
    let (mut query, filters) = filtered::<R>(user, &fields, query, params).await?;
    if let Some(condition) = searchable_condition(&fields, search, &query)? {
        query = query.filter(condition);
    }

    let total = query.clone().count().await?;
    let records = sorted(query, &sort)
        .limit(PAGE_SIZE)
        .offset((page - 1) * PAGE_SIZE)
        .get()
        .await?;

    let rows = index_rows::<R>(user, &shown, &records).await?;
    let resource = describe_resource::<R>(user).await?;
    let (export_url, import_url) = match is_lens {
        true => (Value::Null, Value::Null),
        false => (
            crate::spreadsheet::export_url(R::KEY).await?,
            crate::spreadsheet::import_url(R::KEY, resource["can_create"] == true).await?,
        ),
    };

    Ok(json!({
        "resource": resource,
        "fields": describe_fields(user, R::KEY, &shown, View::Index).await?,
        "rows": rows,
        "pagination": {
            "page": page,
            "per_page": PAGE_SIZE,
            "total": total,
            "last_page": total.div_ceil(PAGE_SIZE).max(1),
        },
        "search": search,
        "sort": sort.prop(&[&shown, &fields]),
        "filters": filters,
        "lenses": lens_links::<R>(),
        "actions": describe_actions::<R>(user).await?,
        "export_url": export_url,
        "import_url": import_url,
    }))
}

enum ImportColumn {
    Id(usize),
    Field(usize, &'static str, &'static str),
}

fn import_columns<R: Resource>(headers: &[String]) -> (Vec<ImportColumn>, Vec<String>) {
    let fields = R::fields();
    let mut seen: Vec<String> = Vec::new();
    let mut columns = Vec::new();
    let mut problems = Vec::new();
    for (index, raw) in headers.iter().enumerate() {
        let header = raw.trim();
        if header.is_empty() {
            continue;
        }
        if seen.iter().any(|each| each == header) {
            problems.push(format!("The file has a repeated column \"{header}\"."));
            continue;
        }
        seen.push(header.to_owned());
        if header == "id" {
            columns.push(ImportColumn::Id(index));
            continue;
        }
        let Some(field) = fields.iter().find(|field| field.attribute == header) else {
            problems.push(format!("The file has an unknown column \"{header}\"."));
            continue;
        };
        if field.is_column() && field.is_editable() {
            let component = match field.translator() {
                Some(_) => crate::spreadsheet::TRANSLATIONS,
                None => field.component(),
            };
            columns.push(ImportColumn::Field(index, field.attribute, component));
        }
    }

    (columns, problems)
}

async fn import_rows<R: Resource>(
    user: &R::User,
    headers: Vec<String>,
    rows: Vec<Vec<Cell>>,
    format: &str,
) -> laravel::Result<Result<usize, Vec<String>>>
where
    u64: ComparableTo<<R::Model as Model>::Key>,
{
    let (columns, problems) = import_columns::<R>(&headers);
    if !problems.is_empty() {
        return Ok(Err(problems));
    }
    let filled: Vec<(usize, Vec<Cell>)> = rows
        .into_iter()
        .enumerate()
        .filter(|(_, cells)| !crate::spreadsheet::blank_row(cells))
        .map(|(index, cells)| (index + 2, cells))
        .collect();
    if filled.is_empty() {
        return Ok(Err(vec!["The file has no rows.".to_owned()]));
    }
    if filled.len() > crate::spreadsheet::IMPORT_MAX_ROWS {
        return Ok(Err(vec![format!(
            "The file may not have more than {} rows.",
            crate::spreadsheet::IMPORT_MAX_ROWS
        )]));
    }

    let outcome = laravel::db::transaction(async |_tx| {
        let mut problems = Vec::new();
        let mut imported = 0;
        for (number, cells) in &filled {
            let messages = import_row::<R>(user, &columns, cells, format).await?;
            if messages.is_empty() {
                imported += 1;
            }
            problems.extend(
                messages
                    .into_iter()
                    .map(|message| format!("Row {number}: {message}")),
            );
        }
        if !problems.is_empty() {
            return Err(crate::spreadsheet::Rejected(problems).into());
        }

        Ok(imported)
    })
    .await;

    match outcome {
        Ok(imported) => Ok(Ok(imported)),
        Err(error) => match error.downcast_ref::<crate::spreadsheet::Rejected>() {
            Some(rejected) => Ok(Err(crate::spreadsheet::capped(rejected.0.clone()))),
            None => Err(error),
        },
    }
}

async fn import_row<R: Resource>(
    user: &R::User,
    columns: &[ImportColumn],
    cells: &[Cell],
    format: &str,
) -> laravel::Result<Vec<String>>
where
    u64: ComparableTo<<R::Model as Model>::Key>,
{
    let mut values = Map::new();
    let mut id = None;
    for column in columns {
        let (index, field) = match column {
            ImportColumn::Id(index) => (*index, None),
            ImportColumn::Field(index, attribute, component) => {
                (*index, Some((*attribute, *component)))
            }
        };
        let cell =
            crate::spreadsheet::unescaped(cells.get(index).cloned().unwrap_or(Cell::Empty), format);
        let Some((attribute, component)) = field else {
            let Ok(parsed) = crate::spreadsheet::import_id(&cell) else {
                return Ok(vec!["The selected id is invalid.".to_owned()]);
            };
            id = parsed;
            continue;
        };
        values.insert(
            attribute.to_owned(),
            crate::spreadsheet::import_value(component, cell),
        );
    }

    let saved = match id {
        Some(id) => update::<R>(user, id, values).await,
        None => store_record::<R>(user, values).await.map(|_| ()),
    };
    let Err(error) = saved else {
        return Ok(Vec::new());
    };
    if let Some(invalid) = error.downcast_ref::<InvalidInput>() {
        return Ok(invalid.errors().values().flatten().cloned().collect());
    }

    match error.status().as_u16() {
        404 => Ok(vec!["The selected id is invalid.".to_owned()]),
        403 => Ok(vec!["This action is unauthorized.".to_owned()]),
        _ => Err(error),
    }
}

const GLOBAL_SEARCH_LIMIT: usize = 5;
const GLOBAL_SEARCH_BATCH: u64 = 25;
const GLOBAL_SEARCH_SCAN: u64 = 200;

async fn global_search<R: Resource>(user: &R::User, term: &str) -> laravel::Result<Vec<Value>> {
    let fields = R::fields();
    if !R::GLOBALLY_SEARCHABLE || !searches(&fields, term) {
        return Ok(Vec::new());
    }
    if !R::view_any(user).await?.allowed() {
        return Ok(Vec::new());
    }
    let mut results = Vec::new();
    let mut offset = 0;
    while offset < GLOBAL_SEARCH_SCAN {
        let mut query = R::scope(user, R::query()).await?;
        if let Some(condition) = searchable_condition(&fields, term, &query)? {
            query = query.filter(condition);
        }
        let records = sorted(query, &default_sort(R::order_by()))
            .limit(GLOBAL_SEARCH_BATCH)
            .offset(offset)
            .get()
            .await?;
        for record in &records {
            if !R::view(user, record).await?.allowed() {
                continue;
            }
            let id = R::record_id(record);
            results.push(json!({
                "id": id,
                "title": R::title(record),
                "href": format!("{}/resources/{}/{id}", crate::panel_path(), R::KEY),
            }));
            if results.len() == GLOBAL_SEARCH_LIMIT {
                return Ok(results);
            }
        }
        if (records.len() as u64) < GLOBAL_SEARCH_BATCH {
            break;
        }
        offset += GLOBAL_SEARCH_BATCH;
    }

    Ok(results)
}

async fn export_rows<R: Resource>(
    user: &R::User,
    search: &str,
    params: &HashMap<String, String>,
    format: &str,
) -> laravel::Result<(Vec<String>, Vec<Vec<Cell>>)> {
    R::view_any(user).await?.authorize()?;

    let fields = R::fields();
    let query = R::scope(user, R::query()).await?;
    let (mut query, _) = filtered::<R>(user, &fields, query, params).await?;
    if let Some(condition) = searchable_condition(&fields, search, &query)? {
        query = query.filter(condition);
    }
    let sort = requested_sort(&fields, params, R::order_by());
    let records = sorted(query, &sort).get().await?;

    let columns: Vec<_> = fields
        .iter()
        .filter(|field| field.is_column() && field.shows_on(View::Detail))
        .collect();
    let mut headers = vec!["id".to_owned()];
    headers.extend(columns.iter().map(|field| field.attribute.to_owned()));
    let mut rows = Vec::with_capacity(records.len());
    for record in &records {
        if !R::view(user, record).await?.allowed() {
            continue;
        }
        let mut row = vec![Cell::Integer(R::record_id(record) as i64)];
        row.extend(
            columns
                .iter()
                .map(|field| crate::spreadsheet::export_cell(field.value(record), format)),
        );
        rows.push(row);
    }

    Ok((headers, rows))
}

async fn index_rows<R: Resource>(
    user: &R::User,
    fields: &[Field<R::Model, R::User>],
    records: &[R::Model],
) -> laravel::Result<Vec<Value>> {
    let related = related_values(user, fields, records, View::Index).await?;
    let mut rows = Vec::with_capacity(records.len());
    for record in records {
        rows.push(index_row::<R>(user, fields, record, &related).await?);
    }

    Ok(rows)
}

pub(crate) async fn relation_index<R: Resource>(
    user: R::User,
    query: RelationQuery,
    link: Link,
) -> laravel::Result<Value> {
    let (hidden, fields): (Vec<_>, Vec<_>) = R::fields()
        .into_iter()
        .partition(|field| field.attribute == link.hide);
    let mut scoped = R::scope(&user, R::query()).await?;
    for condition in link.conditions {
        scoped = scoped.filter(condition);
    }
    if let Some(condition) = searchable_condition(&fields, &query.search, &scoped)? {
        scoped = scoped.filter(condition);
    }

    // Every row holds the parent's id in the hidden link column, and a morph
    // card's rows all share one type and id, so ordering by any of them does nothing: the
    // card skips them for the next default column.
    let defaults = R::order_by()
        .into_iter()
        .filter(|order| order.column != link.hide && !link.same_on_every_row.contains(&order.column))
        .collect();
    let sort = sort_of(
        &fields,
        query.sort.as_deref(),
        query.direction.as_deref(),
        defaults,
    );

    let total = scoped.clone().count().await?;
    let records = sorted(scoped, &sort)
        .limit(RELATION_PAGE_SIZE)
        .offset((query.page - 1) * RELATION_PAGE_SIZE)
        .get()
        .await?;
    let rows = index_rows::<R>(&user, &fields, &records).await?;
    let resource = describe_resource::<R>(&user).await?;
    let create_href = match resource["can_create"].as_bool().filter(|_| link.creatable) {
        Some(true) => json!(format!(
            "{}/resources/{}/new?via={}&via_id={}",
            crate::panel_path(),
            R::KEY,
            query.via,
            query.parent_id
        )),
        _ => Value::Null,
    };

    Ok(json!({
        "resource": resource,
        "fields": describe_fields(&user, R::KEY, &fields, View::Index).await?,
        "rows": rows,
        "pagination": {
            "page": query.page,
            "per_page": RELATION_PAGE_SIZE,
            "total": total,
            "last_page": total.div_ceil(RELATION_PAGE_SIZE).max(1),
        },
        "search": query.search,
        "sort": sort.prop(&[&fields, &hidden]),
        "create_href": create_href,
    }))
}

async fn index_row<R: Resource>(
    user: &R::User,
    fields: &[Field<R::Model, R::User>],
    record: &R::Model,
    related: &RelatedValues,
) -> laravel::Result<Value> {
    let view = R::view(user, record).await?.allowed();
    let update = R::update(user, record).await?.allowed();
    let delete = R::delete(user, record).await?.allowed();
    let actions = runnable_actions::<R>(user, record, view).await?;
    let mut values = values_of(fields, record, View::Index, related);
    load_checklists(
        user,
        fields,
        record,
        View::Index,
        &mut values,
        &media_url::<R>(record),
    )
    .await?;

    Ok(json!({
        "id": R::record_id(record),
        "values": values,
        "can": { "view": view, "update": update, "delete": delete, "actions": actions },
    }))
}

fn crumb_of<R: Resource>(record: &R::Model) -> RecordCrumb {
    let parent = R::fields()
        .iter()
        .find(|field| field.is_parent())
        .and_then(|field| field.value(record).as_u64());

    let title = R::title(record);
    let title = match title.is_empty() {
        true => format!("{} #{}", R::NAME, R::record_id(record)),
        false => title,
    };

    RecordCrumb { title, parent }
}

async fn show_record<R: Resource>(
    user: &R::User,
    id: u64,
    params: RelationParams,
) -> laravel::Result<(Props, RecordCrumb)>
where
    u64: ComparableTo<<R::Model as Model>::Key>,
{
    let record = find_scoped::<R>(user, id).await?;
    R::view(user, &record).await?.authorize()?;

    let fields = R::fields();
    let update = R::update(user, &record).await?.allowed();
    let delete = R::delete(user, &record).await?.allowed();

    let mut relations = Props::new();
    let mut hidden = Vec::new();
    for field in &fields {
        let Some(children) = field.children() else {
            continue;
        };
        if !(children.listed)(user).await? {
            hidden.push(field.attribute);
            continue;
        }
        let index = children.index.clone();
        let owner = user.clone();
        let query = RelationQuery {
            parent_id: id,
            search: params.search(field.attribute),
            page: params.page(field.attribute),
            sort: params.sort(field.attribute),
            direction: params.direction(field.attribute),
            via: R::KEY,
        };
        let closed = field.is_collapsed() || field.tab_name().is_some();
        let load = move || index(owner, query);
        let prop = if closed {
            inertia::optional(load)
        } else {
            inertia::defer(load)
        };
        relations.insert(format!("relations.{}", field.attribute), prop);
    }
    let shown: Vec<_> = fields
        .into_iter()
        .filter(|field| !hidden.contains(&field.attribute))
        .collect();

    let values = detail_values::<R>(user, &shown, &record).await?;
    let runnable = runnable_actions::<R>(user, &record, true).await?;

    let mut props = Props::new();
    props.insert("resource", describe_resource::<R>(user).await?);
    props.insert(
        "fields",
        describe_fields(user, R::KEY, &shown, View::Detail).await?,
    );
    props.insert("actions", json!(describe_actions::<R>(user).await?));
    props.insert(
        "record",
        json!({
            "id": R::record_id(&record),
            "title": R::title(&record),
            "values": values,
            "can": { "update": update, "delete": delete, "actions": runnable },
        }),
    );
    props.extend(relations);

    Ok((props, crumb_of::<R>(&record)))
}

fn validate_parents<R: Resource>() -> Result<(), String> {
    let parents: Vec<&str> = R::fields()
        .iter()
        .filter(|field| field.is_parent())
        .map(|field| field.attribute)
        .collect();
    if let [first, second, ..] = parents.as_slice() {
        return Err(format!(
            "panel: {:?} has two parent fields, {first:?} and {second:?}",
            R::KEY
        ));
    }

    Ok(())
}

const ACTION_COMPONENTS: [&str; 4] = ["text", "number", "select", "date"];

fn validate_translatable<R: Resource>() -> Result<(), String> {
    for field in R::fields()
        .iter()
        .filter(|field| field.translator().is_some())
    {
        if field.locale_list().is_empty() {
            return Err(format!(
                "panel: translatable field {:?} on {:?} has no locales",
                field.attribute,
                R::KEY
            ));
        }
        if field.is_searchable() {
            return Err(format!(
                "panel: translatable field {:?} on {:?} can't be searchable",
                field.attribute,
                R::KEY
            ));
        }
    }

    Ok(())
}

fn validate_actions<R: Resource>() -> Result<(), String> {
    let mut seen = HashSet::new();
    for action in R::actions() {
        if !valid_key(action.key) {
            return Err(format!(
                "panel: action key {:?} on {:?} must start with a lowercase letter and use only lowercase letters, digits and dashes",
                action.key,
                R::KEY
            ));
        }
        if !seen.insert(action.key) {
            return Err(format!(
                "panel: two actions on {:?} use the key {:?}",
                R::KEY,
                action.key
            ));
        }
        for field in &action.fields {
            if field.attribute == "ids" {
                return Err(format!(
                    "panel: action {:?} on {:?} can't name a field \"ids\"",
                    action.key,
                    R::KEY
                ));
            }
            if field.media_parts().is_some() {
                check_action_media::<R>(&action, field)?;
                continue;
            }
            if !ACTION_COMPONENTS.contains(&field.component()) || field.translator().is_some() {
                return Err(format!(
                    "panel: action {:?} on {:?} can't ask for {:?}: only text, number, select, date and media fields can",
                    action.key,
                    R::KEY,
                    field.attribute
                ));
            }
            if field.is_select() && !field.has_lookup() {
                return Err(format!(
                    "panel: action {:?} on {:?} select {:?} has no options",
                    action.key,
                    R::KEY,
                    field.attribute
                ));
            }
        }
    }

    Ok(())
}

fn check_action_media<R: Resource>(
    action: &Action<R::Model, R::User>,
    field: &Field<R::Model, R::User>,
) -> Result<(), String> {
    if action.bulk {
        return Err(format!(
            "panel: bulk action {:?} on {:?} can't have media field {:?}",
            action.key,
            R::KEY,
            field.attribute
        ));
    }
    let mirrored = R::fields()
        .iter()
        .any(|listed| listed.attribute == field.attribute && listed.media_parts().is_some());
    if !mirrored {
        return Err(format!(
            "panel: action {:?} on {:?} has media field {:?} that isn't a media field of the resource",
            action.key,
            R::KEY,
            field.attribute
        ));
    }

    Ok(())
}

async fn describe_actions<R: Resource>(user: &R::User) -> laravel::Result<Vec<Value>> {
    let mut descriptors = Vec::new();
    for action in R::actions() {
        let mut fields = Vec::new();
        for field in &action.fields {
            let mut descriptor = field.descriptor(user).await?;
            descriptor["visibility"] = json!({ "index": false, "detail": false, "form": true });
            if field.media_parts().is_some() {
                descriptor["upload_url"] = json!(format!(
                    "{}/uploads/{}/actions/{}/{}",
                    crate::panel_path(),
                    R::KEY,
                    action.key,
                    field.attribute
                ));
            }
            fields.push(descriptor);
        }
        descriptors.push(json!({
            "key": action.key,
            "label": action.label,
            "bulk": action.bulk,
            "destructive": action.destructive,
            "confirm": action.confirm,
            "fields": fields,
        }));
    }

    Ok(descriptors)
}

async fn runnable_actions<R: Resource>(
    user: &R::User,
    record: &R::Model,
    viewable: bool,
) -> laravel::Result<Vec<&'static str>> {
    if !viewable {
        return Ok(Vec::new());
    }

    let mut runnable = Vec::new();
    for action in R::actions() {
        if !crate::action_allowed(user, R::KEY, action.key).await? {
            continue;
        }
        if action.allows(user, record) {
            runnable.push(action.key);
        }
    }

    Ok(runnable)
}

async fn run_action<R: Resource>(
    user: &R::User,
    key: &str,
    body: Map<String, Value>,
) -> laravel::Result<Option<String>>
where
    u64: ComparableTo<<R::Model as Model>::Key>,
{
    let Some(action) = R::actions().into_iter().find(|action| action.key == key) else {
        return Ok(None);
    };
    R::view_any(user).await?.authorize()?;
    Access::from(crate::action_allowed(user, R::KEY, action.key).await?).authorize()?;
    let ids = action_ids(&action, body.get("ids"))?;
    let input = validate_action_input(user, &action, &body).await?;
    let ran = crate::teams::action_ran_hook::<R::User>().await?;

    let mut failures = Vec::new();
    for id in &ids {
        let reason = match run_and_record::<R>(user, &action, *id, input.clone(), ran.clone()).await
        {
            Ok(reason) => reason,
            Err(error) => {
                let Some(invalid) = error.downcast_ref::<InvalidInput>() else {
                    return Err(error);
                };
                if ids.len() == 1 {
                    return Err(error);
                }
                Some(first_message(invalid))
            }
        };
        if let Some(reason) = reason {
            failures.push(Failure { id: *id, reason });
        }
    }
    if failures.is_empty() {
        crate::media::clear_staged(&crate::media::owner_of(user), R::KEY, &input.media).await;
    }

    Ok(Some(summary(action.label, R::NAME, ids.len(), &failures)))
}

async fn run_and_record<R: Resource>(
    user: &R::User,
    action: &Action<R::Model, R::User>,
    id: u64,
    input: ActionInput,
    ran: Option<crate::teams::ActionRan<R::User>>,
) -> laravel::Result<Option<String>>
where
    u64: ComparableTo<<R::Model as Model>::Key>,
{
    if ran.is_none() && input.media.is_empty() {
        return run_one::<R>(user, action, id, input).await;
    }

    laravel::db::transaction(async |_tx| {
        let reason = run_one::<R>(user, action, id, input).await?;
        if reason.is_some() {
            return Ok(reason);
        }
        let Some(ran) = ran else {
            return Ok(None);
        };
        ran(user.clone(), R::KEY, action.key, id).await?;

        Ok(None)
    })
    .await
}

async fn run_one<R: Resource>(
    user: &R::User,
    action: &Action<R::Model, R::User>,
    id: u64,
    input: ActionInput,
) -> laravel::Result<Option<String>>
where
    u64: ComparableTo<<R::Model as Model>::Key>,
{
    let Some(record) = R::scope(user, R::query())
        .await?
        .filter(<R::Model as Model>::META.key.eq(id))
        .first()
        .await?
    else {
        return Ok(Some("not found".to_owned()));
    };
    if !R::view(user, &record).await?.allowed() {
        return Ok(Some("not found".to_owned()));
    }
    if !action.allows(user, &record) {
        return Ok(Some("not allowed".to_owned()));
    }
    let media = input.media.clone();
    (action.run)(user.clone(), record.clone(), input).await?;
    append_action_media::<R>(user, action, record, media).await?;

    Ok(None)
}

async fn append_action_media<R: Resource>(
    user: &R::User,
    action: &Action<R::Model, R::User>,
    record: R::Model,
    media: Vec<(&'static str, Vec<Value>)>,
) -> laravel::Result<()> {
    for (attribute, references) in media {
        if references.is_empty() {
            continue;
        }
        let Some(field) = action
            .fields
            .iter()
            .find(|field| field.attribute == attribute)
        else {
            continue;
        };
        crate::media::append(user, R::KEY, field, record.clone(), references).await?;
    }

    Ok(())
}

fn action_ids<M, U>(action: &Action<M, U>, raw: Option<&Value>) -> laravel::Result<Vec<u64>> {
    let ids: Option<Vec<u64>> = raw
        .and_then(Value::as_array)
        .map(|list| list.iter().map(Value::as_u64).collect::<Option<Vec<u64>>>())
        .unwrap_or_default();
    let message = match &ids {
        None => Some("Select at least one record.".to_owned()),
        Some(list) if list.is_empty() => Some("Select at least one record.".to_owned()),
        Some(list) if list.len() > MAX_ACTION_RECORDS => {
            Some(format!("Select at most {MAX_ACTION_RECORDS} records."))
        }
        Some(list) if list.len() > 1 && !action.bulk => {
            Some(format!("{} runs on one record at a time.", action.label))
        }
        Some(_) => None,
    };
    if let Some(message) = message {
        return Err(InvalidInput::new().with("ids", message).into());
    }

    Ok(ids.unwrap_or_default())
}

fn action_media_references<M: Model, U>(
    field: &Field<M, U>,
    value: Option<&Value>,
) -> Result<Vec<Value>, String> {
    let references = crate::media::checked_references(field, value.unwrap_or(&Value::Null))?;
    if references
        .iter()
        .any(|reference| reference.get("upload").is_none())
    {
        return Err(field.selected_message());
    }
    if references.is_empty() && field.is_required() {
        return Err(field.required_message());
    }

    Ok(references)
}

async fn validate_action_input<M: Model, U>(
    user: &U,
    action: &Action<M, U>,
    body: &Map<String, Value>,
) -> laravel::Result<ActionInput> {
    let mut errors = InvalidInput::new();
    for attribute in body.keys() {
        if attribute != "ids"
            && !action
                .fields
                .iter()
                .any(|field| field.attribute == attribute)
        {
            errors.add(
                attribute.clone(),
                format!("{} has no field \"{attribute}\".", action.label),
            );
        }
    }

    let mut values = Map::new();
    let mut media = Vec::new();
    for field in &action.fields {
        let attribute = field.attribute.to_owned();
        if field.media_parts().is_some() {
            match action_media_references(field, body.get(&attribute)) {
                Ok(references) => media.push((field.attribute, references)),
                Err(message) => {
                    errors.add(attribute, message);
                }
            }
            continue;
        }
        let value = match body.get(&attribute) {
            Some(value) if !value.is_null() && value.as_str() != Some("") => value,
            _ => {
                if field.is_required() {
                    errors.add(attribute, field.required_message());
                }
                continue;
            }
        };
        match checked_value(user, field, value).await? {
            Ok(value) => {
                values.insert(attribute, value);
            }
            Err(message) => {
                errors.add(attribute, message);
            }
        }
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }

    Ok(ActionInput::new(values, media))
}

async fn checked_value<M: Model, U>(
    user: &U,
    field: &Field<M, U>,
    value: &Value,
) -> laravel::Result<Result<Value, String>> {
    let value = match field.normalize(value) {
        Ok(value) => value,
        Err(message) => return Ok(Err(message)),
    };
    if let Some(message) = field.bounds_message(&value) {
        return Ok(Err(message));
    }
    if !field.allows_option(user, &value).await? {
        return Ok(Err(field.selected_message()));
    }
    if let Some(message) = field.rule_message(&value) {
        return Ok(Err(message));
    }
    if field.write(Values::new(), value.clone()).is_err() {
        return Ok(Err(field.type_message()));
    }

    Ok(Ok(value))
}

fn first_message(invalid: &InvalidInput) -> String {
    invalid.errors().values().flatten().next().map_or_else(
        || "invalid".to_owned(),
        |message| message.trim_end_matches('.').to_owned(),
    )
}

async fn find_scoped<R: Resource>(user: &R::User, id: u64) -> laravel::Result<R::Model>
where
    u64: ComparableTo<<R::Model as Model>::Key>,
{
    R::scope(user, R::query())
        .await?
        .filter(<R::Model as Model>::META.key.eq(id))
        .first_or_fail()
        .await
}

async fn describe_resource<R: Resource>(user: &R::User) -> laravel::Result<Value> {
    let can_create = R::create(user).await?.allowed();

    Ok(json!({
        "key": R::KEY,
        "label": R::LABEL,
        "singular_label": R::NAME,
        "can_create": can_create,
    }))
}

async fn describe_fields<U: Clone>(
    user: &U,
    resource: &str,
    fields: &[Field<impl Model, U>],
    view: View,
) -> laravel::Result<Vec<Value>> {
    let mut descriptors = Vec::new();
    let rendered = crate::teams::markdown_renderer().await?.is_some();
    for field in fields.iter().filter(|field| field.shows_on(view)) {
        let mut descriptor = field.descriptor(user).await?;
        if field.is_markdown() {
            descriptor["rendered"] = json!(rendered);
        }
        if field.media_parts().is_some() {
            descriptor["upload_url"] = json!(format!(
                "{}/uploads/{resource}/{}",
                crate::panel_path(),
                field.attribute
            ));
        }
        if let Some(checklist) = field.checklist_parts() {
            let options = (checklist.options)(user.clone()).await?;
            descriptor["options"] =
                Value::Array(options.iter().map(SelectOption::describe).collect());
        }
        if let (Some(relation), View::Form) = (field.relation(), view) {
            let options: Vec<Value> = (relation.options)(user)
                .await?
                .into_iter()
                .map(|option| json!({ "value": option.value, "label": option.label }))
                .collect();
            descriptor["options"] = Value::Array(options);
        }
        descriptors.push(descriptor);
    }

    Ok(descriptors)
}

async fn detail_values<R: Resource>(
    user: &R::User,
    fields: &[Field<R::Model, R::User>],
    record: &R::Model,
) -> laravel::Result<Map<String, Value>> {
    let related = related_values(user, fields, std::slice::from_ref(record), View::Detail).await?;
    let mut values = values_of(fields, record, View::Detail, &related);
    load_checklists(
        user,
        fields,
        record,
        View::Detail,
        &mut values,
        &media_url::<R>(record),
    )
    .await?;
    render_markdown(fields, &mut values).await?;

    Ok(values)
}

fn values_of<M: Model, U>(
    fields: &[Field<M, U>],
    record: &M,
    view: View,
    related: &RelatedValues,
) -> Map<String, Value> {
    fields
        .iter()
        .filter(|field| {
            field.shows_on(view)
                && (field.is_column() || field.is_computed() || field.morph().is_some())
        })
        .map(|field| {
            if let Some(morph) = field.morph() {
                let key = format!("{}:{}", field.attribute, (morph.type_of)(record));
                let value = related
                    .get(&key)
                    .and_then(|values| values.get(&(morph.id_of)(record)))
                    .cloned()
                    .unwrap_or(Value::Null);

                return (field.attribute.to_owned(), value);
            }
            let value = field.value(record);
            let resolved = related
                .get(field.attribute)
                .zip(value.as_u64())
                .and_then(|(values, id)| values.get(&id).cloned());

            (field.attribute.to_owned(), resolved.unwrap_or(value))
        })
        .collect()
}

async fn related_values<M: Model, U>(
    user: &U,
    fields: &[Field<M, U>],
    records: &[M],
    view: View,
) -> laravel::Result<RelatedValues> {
    let mut resolved = RelatedValues::new();
    for field in fields.iter().filter(|field| field.shows_on(view)) {
        if let Some(morph) = field.morph() {
            let mut by_type: std::collections::HashMap<String, Vec<u64>> =
                std::collections::HashMap::new();
            for record in records {
                by_type
                    .entry((morph.type_of)(record))
                    .or_default()
                    .push((morph.id_of)(record));
            }
            for (value, ids) in by_type {
                let Some(target) = morph.target(&value) else {
                    return Err(laravel::Error::msg(format!(
                        "panel: a record has morph type {value:?}, which field {:?} doesn't declare",
                        field.attribute
                    )));
                };
                let related = (target.relation.related)(user, ids.clone()).await?;
                let values = ids
                    .into_iter()
                    .map(|id| {
                        let mut related = related_value(id, &related, target.relation.href(id));
                        related["type"] = json!(value);

                        (id, related)
                    })
                    .collect();
                resolved.insert(format!("{}:{}", field.attribute, value), values);
            }
            continue;
        }
        let Some(relation) = field.relation() else {
            continue;
        };
        let ids: Vec<u64> = records
            .iter()
            .filter_map(|record| field.value(record).as_u64())
            .collect();
        let related = (relation.related)(user, ids.clone()).await?;
        let values = ids
            .into_iter()
            .map(|id| (id, related_value(id, &related, relation.href(id))))
            .collect();
        resolved.insert(field.attribute.to_owned(), values);
    }

    Ok(resolved)
}

pub async fn read<R: Resource>(user: &R::User, id: u64) -> laravel::Result<Value>
where
    u64: ComparableTo<<R::Model as Model>::Key>,
{
    let record = find_scoped::<R>(user, id).await?;
    R::view(user, &record).await?.authorize()?;

    Ok(Value::Object(column_values::<R>(&record)))
}

pub fn column_values<R: Resource>(record: &R::Model) -> Map<String, Value> {
    R::fields()
        .iter()
        .filter(|field| field.is_column())
        .map(|field| (field.attribute.to_owned(), field.value(record)))
        .collect()
}

pub fn column_labels<R: Resource>() -> Vec<(&'static str, &'static str)> {
    R::fields()
        .iter()
        .filter(|field| field.is_column())
        .map(|field| (field.attribute, field.label))
        .collect()
}

pub async fn update<R: Resource>(
    user: &R::User,
    id: u64,
    values: Map<String, Value>,
) -> laravel::Result<()>
where
    u64: ComparableTo<<R::Model as Model>::Key>,
{
    let ValidForm {
        assignments,
        written,
        lists,
    } = validate_form::<R>(user, &values, Some(id), true).await?;

    let record = find_scoped::<R>(user, id).await?;
    R::update(user, &record).await?.authorize()?;
    let staged = lists.clone();

    laravel::db::transaction(async |_tx| {
        if written {
            R::query()
                .filter(<R::Model as Model>::META.key.eq(id))
                .update_values(assignments)
                .await?;
            let after = R::query()
                .filter(<R::Model as Model>::META.key.eq(id))
                .first_or_fail()
                .await?;
            let changes = Changes::between(record.clone(), after.clone());
            if !changes.is_empty() {
                laravel::event::dispatch(Updated {
                    model: after,
                    changes,
                })
                .await?;
            }
        }
        if lists.is_empty() {
            return Ok(());
        }
        let saved = R::query()
            .filter(<R::Model as Model>::META.key.eq(id))
            .first_or_fail()
            .await?;

        save_checklists::<R>(user, saved, lists).await
    })
    .await?;
    crate::media::clear_staged(&crate::media::owner_of(user), R::KEY, &staged).await;

    Ok(())
}

type Lists = Vec<(&'static str, Vec<Value>)>;

async fn save_checklists<R: Resource>(
    user: &R::User,
    record: R::Model,
    lists: Lists,
) -> laravel::Result<()> {
    let fields = R::fields();
    for (attribute, values) in lists {
        if let Some(field) = fields
            .iter()
            .find(|field| field.attribute == attribute && field.media_parts().is_some())
        {
            crate::media::save(user, R::KEY, field, record.clone(), values).await?;
            continue;
        }
        let Some(checklist) = fields
            .iter()
            .find(|field| field.attribute == attribute)
            .and_then(Field::checklist_parts)
        else {
            continue;
        };
        (checklist.save)(user.clone(), record.clone(), values).await?;
    }

    Ok(())
}

fn media_url<R: Resource>(record: &R::Model) -> String {
    format!(
        "{}/resources/{}/{}/media",
        crate::panel_path(),
        R::KEY,
        R::record_id(record)
    )
}

async fn load_checklists<M: Model, U: Clone>(
    user: &U,
    fields: &[Field<M, U>],
    record: &M,
    view: View,
    values: &mut Map<String, Value>,
    media_url: &str,
) -> laravel::Result<()> {
    for field in fields.iter().filter(|field| field.shows_on(view)) {
        if let Some(display) = field.translator() {
            let stored = values.get(field.attribute).cloned().unwrap_or(Value::Null);
            let shown = match view {
                View::Index => match display(stored).await? {
                    Value::String(text) if text.is_empty() => Value::Null,
                    shown => shown,
                },
                _ => field.translations(&stored),
            };
            values.insert(field.attribute.to_owned(), shown);
            continue;
        }
        if let Some(resolve) = field.resolver() {
            let resolved = resolve(user.clone(), record.clone()).await?;
            values.insert(field.attribute.to_owned(), resolved);
            continue;
        }
        if let Some(media) = crate::media::values(field, user, record, media_url).await? {
            values.insert(field.attribute.to_owned(), media);
            continue;
        }
        let Some(checklist) = field.checklist_parts() else {
            continue;
        };
        let loaded = (checklist.load)(user.clone(), record.clone()).await?;
        values.insert(field.attribute.to_owned(), Value::Array(loaded));
    }

    Ok(())
}

async fn render_markdown<M: Model, U>(
    fields: &[Field<M, U>],
    values: &mut Map<String, Value>,
) -> laravel::Result<()> {
    let Some(render) = crate::teams::markdown_renderer().await? else {
        return Ok(());
    };
    for field in fields.iter().filter(|field| field.is_markdown()) {
        if let Some(Value::Object(translations)) = values.get_mut(field.attribute) {
            for text in translations.values_mut() {
                let Some(source) = text.as_str().filter(|source| !source.is_empty()) else {
                    continue;
                };
                *text = Value::String(render(source.to_owned()).await?);
            }
            continue;
        }
        let Some(source) = values.get(field.attribute).and_then(Value::as_str) else {
            continue;
        };
        if source.is_empty() {
            continue;
        }
        let html = render(source.to_owned()).await?;
        values.insert(field.attribute.to_owned(), Value::String(html));
    }

    Ok(())
}

fn printed(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

async fn checked_list<M: Model, U: Clone>(
    user: &U,
    field: &Field<M, U>,
    value: &Value,
) -> laravel::Result<Result<Vec<Value>, String>> {
    if field.is_tags() {
        return Ok(field.checked_tags(value));
    }
    let Some(posted) = value.as_array() else {
        return Ok(Err(field.type_message()));
    };
    let Some(checklist) = field.checklist_parts() else {
        return Ok(Err(field.type_message()));
    };
    let options = (checklist.options)(user.clone()).await?;
    let mut chosen = Vec::with_capacity(posted.len());
    for item in posted {
        let Some(option) = options
            .iter()
            .find(|option| printed(&option.value) == printed(item))
        else {
            return Ok(Err(field.selected_message()));
        };
        chosen.push(option.value.clone());
    }

    Ok(Ok(chosen))
}

async fn store_record<R: Resource>(
    user: &R::User,
    values: Map<String, Value>,
) -> laravel::Result<u64>
where
    u64: ComparableTo<<R::Model as Model>::Key>,
{
    R::create(user).await?.authorize()?;

    let now = laravel::now().timestamp();
    let ValidForm {
        assignments, lists, ..
    } = validate_form::<R>(user, &values, None, false).await?;
    let assignments = R::defaults(user, assignments)
        .await?
        .set("created_at", now)
        .set("updated_at", now);
    let staged = lists.clone();

    let id = laravel::db::transaction(async |_tx| {
        let id = laravel::db::table(<R::Model as Model>::META.table)
            .insert_get_id(assignments, <R::Model as Model>::META.key.name())
            .await? as u64;
        let saved = R::query()
            .filter(<R::Model as Model>::META.key.eq(id))
            .first_or_fail()
            .await?;
        laravel::event::dispatch(Created {
            model: saved.clone(),
        })
        .await?;
        if lists.is_empty() {
            return Ok(id);
        }
        save_checklists::<R>(user, saved, lists).await?;

        Ok(id)
    })
    .await?;
    crate::media::clear_staged(&crate::media::owner_of(user), R::KEY, &staged).await;

    Ok(id)
}

async fn destroy<R: Resource>(user: &R::User, id: u64) -> laravel::Result<()>
where
    u64: ComparableTo<<R::Model as Model>::Key>,
{
    let record = find_scoped::<R>(user, id).await?;
    R::delete(user, &record).await?.authorize()?;

    laravel::db::transaction(async |_tx| {
        R::query()
            .filter(<R::Model as Model>::META.key.eq(id))
            .delete()
            .await?;
        laravel::event::dispatch(Deleted { model: record }).await
    })
    .await
}

async fn form_props<R: Resource>(
    user: &R::User,
    record: Option<u64>,
    via: Option<Via>,
) -> laravel::Result<(Value, RecordCrumb)>
where
    u64: ComparableTo<<R::Model as Model>::Key>,
{
    let fields = R::fields();
    let (mode, values, action, crumb) = match record {
        None => {
            R::create(user).await?.authorize()?;
            let values: Map<String, Value> = fields
                .iter()
                .filter(|field| field.shows_on(View::Form))
                .map(|field| {
                    let listed = field.checklist_parts().is_some() || field.media_parts().is_some();
                    let empty = match listed {
                        true => Value::Array(Vec::new()),
                        false => Value::Null,
                    };

                    (field.attribute.to_owned(), empty)
                })
                .collect();

            (
                "create",
                values,
                json!({ "method": "post", "url": form_url::<R>(None) }),
                RecordCrumb::default(),
            )
        }
        Some(id) => {
            let record = find_scoped::<R>(user, id).await?;
            R::update(user, &record).await?.authorize()?;
            let mut values = values_of(&fields, &record, View::Form, &RelatedValues::new());
            load_checklists(
                user,
                &fields,
                &record,
                View::Form,
                &mut values,
                &media_url::<R>(&record),
            )
            .await?;

            (
                "edit",
                values,
                json!({ "method": "put", "url": form_url::<R>(Some(id)) }),
                crumb_of::<R>(&record),
            )
        }
    };

    let mut values = values;
    let mut descriptors = describe_fields(user, R::KEY, &fields, View::Form).await?;
    if let (Some(via), "create") = (via, mode) {
        lock_via(user, &fields, &via, &mut descriptors, &mut values).await?;
    }

    let props = json!({
        "resource": describe_resource::<R>(user).await?,
        "mode": mode,
        "fields": descriptors,
        "values": values,
        "action": action,
    });

    Ok((props, crumb))
}

async fn lock_via<M: Model, U: laravel::auth::Authenticatable>(
    user: &U,
    fields: &[Field<M, U>],
    via: &Via,
    descriptors: &mut [Value],
    values: &mut Map<String, Value>,
) -> laravel::Result<()> {
    for field in fields.iter().filter(|field| field.shows_on(View::Form)) {
        let Some(relation) = field.relation() else {
            continue;
        };
        if relation.key != via.key || !(relation.in_scope)(user, via.id).await? {
            continue;
        }
        values.insert(field.attribute.to_owned(), json!(via.id));
        for descriptor in descriptors
            .iter_mut()
            .filter(|descriptor| descriptor["attribute"] == field.attribute)
        {
            descriptor["locked"] = json!(true);
        }
    }

    Ok(())
}

fn form_url<R: Resource>(id: Option<u64>) -> String {
    let base = format!("{}/resources/{}", crate::panel_path(), R::KEY);

    match id {
        None => base,
        Some(id) => format!("{base}/{id}"),
    }
}

async fn validate_form<R: Resource>(
    user: &R::User,
    values: &Map<String, Value>,
    record: Option<u64>,
    partial: bool,
) -> laravel::Result<ValidForm>
where
    u64: ComparableTo<<R::Model as Model>::Key>,
{
    let fields = R::fields();
    let mut errors = InvalidInput::new();
    let mut assignments = Values::new();
    let mut lists = Lists::new();
    let mut written = false;

    for attribute in values.keys() {
        if !fields
            .iter()
            .any(|field| field.attribute == attribute && field.is_editable())
        {
            errors.add(
                attribute.clone(),
                format!("{} has no editable field \"{attribute}\".", R::NAME),
            );
        }
    }

    for field in fields.iter().filter(|field| field.is_editable()) {
        let attribute = field.attribute.to_owned();
        if field.media_parts().is_some() {
            let Some(posted) = values.get(&attribute) else {
                continue;
            };
            match crate::media::checked_references(field, posted) {
                Err(message) => {
                    errors.add(attribute, message);
                }
                Ok(references) if references.is_empty() && field.is_required() => {
                    errors.add(attribute, field.required_message());
                }
                Ok(references) => lists.push((field.attribute, references)),
            }
            continue;
        }
        if field.translator().is_some() {
            let Some(posted) = values.get(&attribute).filter(|posted| !posted.is_null()) else {
                if field.is_required() && (!partial || values.contains_key(&attribute)) {
                    errors.add(attribute, field.required_message());
                }
                continue;
            };
            let checked = match field.checked_translations(posted) {
                Ok(checked) => checked,
                Err(message) => {
                    errors.add(attribute, message);
                    continue;
                }
            };
            match field.write(assignments.clone(), checked) {
                Ok(next) => {
                    assignments = next;
                    written = true;
                }
                Err(_) => {
                    errors.add(attribute, field.type_message());
                }
            }
            continue;
        }
        if field.checklist_parts().is_some() {
            let Some(posted) = values.get(&attribute) else {
                continue;
            };
            let posted = match posted {
                Value::Null => Value::Array(Vec::new()),
                other => other.clone(),
            };
            match checked_list(user, field, &posted).await? {
                Err(message) => {
                    errors.add(attribute, message);
                }
                Ok(chosen) if chosen.is_empty() && field.is_required() => {
                    errors.add(attribute, field.required_message());
                }
                Ok(chosen) => lists.push((field.attribute, chosen)),
            }
            continue;
        }
        let value = match values.get(&attribute) {
            Some(value) if !value.is_null() && value.as_str() != Some("") => value,
            _ => {
                if field.is_required() && (!partial || values.contains_key(&attribute)) {
                    errors.add(attribute, field.required_message());
                }
                continue;
            }
        };

        let normalized = match field.normalize(value) {
            Ok(normalized) => normalized,
            Err(message) => {
                errors.add(attribute, message);
                continue;
            }
        };
        let value = &normalized;

        if let Some(message) = field.bounds_message(value) {
            errors.add(attribute, message);
            continue;
        }
        if !field.allows_option(user, value).await? {
            errors.add(attribute, field.selected_message());
            continue;
        }
        if let Some(message) = field.rule_message(value) {
            errors.add(attribute, message);
            continue;
        }
        if field.is_unique() && value_taken::<R>(&attribute, value, record).await? {
            errors.add(attribute, field.taken_message());
            continue;
        }

        match field.write(assignments.clone(), value.clone()) {
            Ok(next) => {
                assignments = next;
                written = true;
            }
            Err(_) => {
                errors.add(attribute, field.type_message());
            }
        }
    }

    if !errors.is_empty() {
        return Err(errors.into());
    }

    Ok(ValidForm {
        assignments,
        written,
        lists,
    })
}

struct ValidForm {
    assignments: Values,
    written: bool,
    lists: Lists,
}

async fn value_taken<R: Resource>(
    attribute: &str,
    value: &Value,
    record: Option<u64>,
) -> laravel::Result<bool>
where
    u64: ComparableTo<<R::Model as Model>::Key>,
{
    let Some(text) = value.as_str() else {
        return Ok(false);
    };
    let mut query = R::query().filter(laravel::db::col(attribute).eq(text.to_owned()));
    if let Some(id) = record {
        query = query.filter(<R::Model as Model>::META.key.ne(id));
    }

    query.exists().await
}

#[cfg(test)]
mod tests {
    use laravel::model::model;

    use super::validate_id;

    #[model]
    pub struct Keyed {
        pub id: u64,
        pub label: String,
    }

    #[model]
    pub struct Unkeyed {
        #[key]
        pub code: u64,
        pub label: String,
    }

    #[test]
    fn a_model_needs_an_id_column() {
        assert_eq!(validate_id::<Keyed>("labels"), Ok(()));
        assert_eq!(
            validate_id::<Unkeyed>("labels"),
            Err(r#"panel: "labels" needs an id column"#.to_owned())
        );
    }
}
