use std::collections::HashMap;

use laravel::model::{ComparableTo, Model};
use serde_json::{Map, Value, json};

use super::{
    PAGE_SIZE, Resource, destroy, detail_values, filtered, find_scoped, index_rows, run_action,
    store_record, update,
};
use crate::field::searchable_condition;
use crate::sorting::{default_sort, sorted};
use crate::tools::{
    ToolFailure, ToolKind, ToolOutcome, ToolSpec, failure_of, field_properties, includes_component,
    object_schema, required_id, tool_name, whole_argument, with_article,
};

fn one<R: Resource>() -> String {
    R::NAME.to_lowercase()
}

fn many<R: Resource>() -> String {
    R::LABEL.to_lowercase()
}

pub(crate) fn specs<R: Resource>() -> Vec<ToolSpec> {
    let prefix = tool_name(R::KEY);
    let one = one::<R>();
    let many = many::<R>();
    let mut specs = vec![
        ToolSpec {
            name: format!("{prefix}_search"),
            title: format!("Search {many}"),
            description: format!("Search {many}, 25 at a time, newest first."),
            read_only: true,
            destructive: false,
            kind: ToolKind::Search,
        },
        ToolSpec {
            name: format!("{prefix}_get"),
            title: format!("Get {}", with_article(&one)),
            description: format!("Get one {one} by its id."),
            read_only: true,
            destructive: false,
            kind: ToolKind::Get,
        },
        ToolSpec {
            name: format!("{prefix}_create"),
            title: format!("Create {}", with_article(&one)),
            description: create_description::<R>(&one),
            read_only: false,
            destructive: false,
            kind: ToolKind::Create,
        },
        ToolSpec {
            name: format!("{prefix}_update"),
            title: format!("Update {}", with_article(&one)),
            description: format!(
                "Update {} by its id. Only the fields you give change.",
                with_article(&one)
            ),
            read_only: false,
            destructive: false,
            kind: ToolKind::Update,
        },
        ToolSpec {
            name: format!("{prefix}_delete"),
            title: format!("Delete {}", with_article(&one)),
            description: format!("Delete {} by its id.", with_article(&one)),
            read_only: false,
            destructive: true,
            kind: ToolKind::Delete,
        },
    ];
    for action in R::actions() {
        specs.push(ToolSpec {
            name: format!("{prefix}_{}", tool_name(action.key)),
            title: action.label.to_owned(),
            description: format!("Run \"{}\" on {many} by their ids.", action.label),
            read_only: false,
            destructive: action.destructive,
            kind: ToolKind::Action(action.key),
        });
    }

    specs
}

fn create_description<R: Resource>(one: &str) -> String {
    let required: Vec<&str> = R::fields()
        .iter()
        .filter(|field| {
            field.is_editable() && field.is_required() && includes_component(field.component())
        })
        .map(|field| field.attribute)
        .collect();
    let description = format!("Create {}.", with_article(one));
    if required.is_empty() {
        return description;
    }

    format!("{description} Required: {}.", required.join(", "))
}

pub(crate) async fn listed<R: Resource>(user: &R::User, kind: &ToolKind) -> laravel::Result<bool> {
    let viewable = R::view_any(user).await?.allowed();
    match kind {
        ToolKind::Create => Ok(R::create(user).await?.allowed()),
        ToolKind::Action(action) if viewable => {
            crate::teams::action_allowed(user, R::KEY, action).await
        }
        ToolKind::Action(_) => Ok(false),
        _ => Ok(viewable),
    }
}

fn id_property<R: Resource>() -> Value {
    json!({ "type": "integer", "minimum": 1, "description": format!("The {}'s id.", one::<R>()) })
}

pub(crate) async fn schema<R: Resource>(
    user: &R::User,
    kind: &ToolKind,
    singular: &(dyn Fn(&str) -> String + Sync),
) -> laravel::Result<Value> {
    match kind {
        ToolKind::Search => search_schema::<R>(user).await,
        ToolKind::Get | ToolKind::Delete => {
            let mut properties = Map::new();
            properties.insert("id".to_owned(), id_property::<R>());

            Ok(object_schema(properties, vec!["id".to_owned()]))
        }
        ToolKind::Create => {
            let (properties, required) = field_properties(&R::fields(), user, singular).await?;

            Ok(object_schema(properties, required))
        }
        ToolKind::Update => {
            let (mut properties, _) = field_properties(&R::fields(), user, singular).await?;
            properties.insert("id".to_owned(), id_property::<R>());

            Ok(object_schema(properties, vec!["id".to_owned()]))
        }
        ToolKind::Action(key) => {
            let actions = R::actions();
            let fields = actions
                .iter()
                .find(|action| action.key == *key)
                .map(|action| action.fields.as_slice())
                .unwrap_or_default();
            let (mut properties, required) = field_properties(fields, user, singular).await?;
            properties.insert(
                "ids".to_owned(),
                json!({
                    "type": "array",
                    "items": { "type": "integer", "minimum": 1 },
                    "minItems": 1,
                    "description": format!("The ids of the {} to run it on.", many::<R>()),
                }),
            );
            let mut all = vec!["ids".to_owned()];
            all.extend(required);

            Ok(object_schema(properties, all))
        }
    }
}

async fn search_schema<R: Resource>(user: &R::User) -> laravel::Result<Value> {
    let (_, descriptors) = filtered::<R>(user, &R::fields(), R::query(), &HashMap::new()).await?;
    let mut filters = Map::new();
    for descriptor in descriptors {
        let key = descriptor["key"].as_str().unwrap_or_default();
        let label = descriptor["label"].as_str().unwrap_or_default();
        if descriptor["kind"] == "date_range" {
            filters.insert(
                format!("{key}_from"),
                json!({ "type": "string", "format": "date", "description": format!("{label} from") }),
            );
            filters.insert(
                format!("{key}_to"),
                json!({ "type": "string", "format": "date", "description": format!("{label} to") }),
            );
            continue;
        }
        filters.insert(
            key.to_owned(),
            json!({ "type": "string", "description": label }),
        );
    }
    let mut filter_schema = object_schema(filters, Vec::new());
    filter_schema["description"] = json!("Filter values, as the list page takes them.");
    let mut properties = Map::new();
    properties.insert(
        "search".to_owned(),
        json!({ "type": "string", "description": "Text to match against the searchable fields." }),
    );
    properties.insert(
        "page".to_owned(),
        json!({ "type": "integer", "minimum": 1, "description": "The page to show, 25 per page." }),
    );
    properties.insert("filters".to_owned(), filter_schema);

    Ok(object_schema(properties, Vec::new()))
}

pub(crate) async fn call<R: Resource>(
    user: &R::User,
    kind: &ToolKind,
    arguments: Map<String, Value>,
) -> laravel::Result<ToolOutcome>
where
    u64: ComparableTo<<R::Model as Model>::Key>,
{
    match kind {
        ToolKind::Search => search::<R>(user, &arguments).await,
        ToolKind::Get => get::<R>(user, &arguments).await,
        ToolKind::Create => create::<R>(user, arguments).await,
        ToolKind::Update => change::<R>(user, arguments).await,
        ToolKind::Delete => remove::<R>(user, &arguments).await,
        ToolKind::Action(key) => act::<R>(user, key, arguments).await,
    }
}

async fn search<R: Resource>(
    user: &R::User,
    arguments: &Map<String, Value>,
) -> laravel::Result<ToolOutcome> {
    let search = match arguments.get("search") {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(text)) => text.clone(),
        Some(_) => {
            return Ok(Err(ToolFailure::invalid(
                "search",
                "The search field must be a string.",
            )));
        }
    };
    let page = match whole_argument(arguments, "page") {
        Ok(page) => page.unwrap_or(1),
        Err(failure) => return Ok(Err(failure)),
    };
    if page < 1 {
        return Ok(Err(ToolFailure::invalid(
            "page",
            "The page field must be at least 1.",
        )));
    }
    let mut params = HashMap::new();
    match arguments.get("filters") {
        None | Some(Value::Null) => {}
        Some(Value::Object(filters)) => {
            for (name, value) in filters {
                let Some(text) = value.as_str() else {
                    let field = format!("filters.{name}");
                    let message = format!("The {field} field must be a string.");
                    return Ok(Err(ToolFailure::invalid(&field, message)));
                };
                params.insert(format!("filter_{name}"), text.to_owned());
            }
        }
        Some(_) => {
            return Ok(Err(ToolFailure::invalid(
                "filters",
                "The filters field must be an object.",
            )));
        }
    }

    if let Err(error) = R::view_any(user).await?.authorize() {
        return failure_of(error, &one::<R>(), 0).map(Err);
    }
    let fields = R::fields();
    let query = R::scope(user, R::query()).await?;
    let (mut query, _) = filtered::<R>(user, &fields, query, &params).await?;
    if let Some(condition) = searchable_condition(&fields, &search, &query)? {
        query = query.filter(condition);
    }
    let page = page as u64;
    let total = query.clone().count().await?;
    let records = sorted(query, &default_sort(R::order_by()))
        .limit(PAGE_SIZE)
        .offset((page - 1) * PAGE_SIZE)
        .get()
        .await?;
    let rows = index_rows::<R>(user, &fields, &records).await?;
    let listed: Vec<Value> = rows
        .iter()
        .zip(&records)
        .map(|(row, record)| json!({ "id": row["id"], "title": R::title(record), "values": row["values"] }))
        .collect();

    Ok(Ok(vec![json!({
        "type": "records",
        "resource": R::KEY,
        "records": listed,
        "page": page,
        "per_page": PAGE_SIZE,
        "total": total,
        "last_page": total.div_ceil(PAGE_SIZE).max(1),
    })]))
}

async fn record_block<R: Resource>(
    user: &R::User,
    id: u64,
) -> laravel::Result<Result<Value, ToolFailure>>
where
    u64: ComparableTo<<R::Model as Model>::Key>,
{
    let record = match find_scoped::<R>(user, id).await {
        Ok(record) => record,
        Err(error) => return failure_of(error, &one::<R>(), id).map(Err),
    };
    if let Err(error) = R::view(user, &record).await?.authorize() {
        return failure_of(error, &one::<R>(), id).map(Err);
    }
    let values = detail_values::<R>(user, &R::fields(), &record).await?;

    Ok(Ok(json!({
        "type": "record",
        "resource": R::KEY,
        "id": R::record_id(&record),
        "title": R::title(&record),
        "values": values,
    })))
}

async fn get<R: Resource>(
    user: &R::User,
    arguments: &Map<String, Value>,
) -> laravel::Result<ToolOutcome>
where
    u64: ComparableTo<<R::Model as Model>::Key>,
{
    let id = match required_id(arguments) {
        Ok(id) => id,
        Err(failure) => return Ok(Err(failure)),
    };

    Ok(record_block::<R>(user, id).await?.map(|block| vec![block]))
}

async fn create<R: Resource>(
    user: &R::User,
    arguments: Map<String, Value>,
) -> laravel::Result<ToolOutcome>
where
    u64: ComparableTo<<R::Model as Model>::Key>,
{
    let id = match store_record::<R>(user, arguments).await {
        Ok(id) => id,
        Err(error) => return failure_of(error, &one::<R>(), 0).map(Err),
    };
    let created = json!({ "type": "text", "text": format!("Created {} #{id}.", one::<R>()) });

    Ok(Ok(match record_block::<R>(user, id).await? {
        Ok(block) => vec![created, block],
        Err(_) => vec![created],
    }))
}

async fn change<R: Resource>(
    user: &R::User,
    mut arguments: Map<String, Value>,
) -> laravel::Result<ToolOutcome>
where
    u64: ComparableTo<<R::Model as Model>::Key>,
{
    let id = match required_id(&arguments) {
        Ok(id) => id,
        Err(failure) => return Ok(Err(failure)),
    };
    arguments.remove("id");
    if let Err(error) = update::<R>(user, id, arguments).await {
        return failure_of(error, &one::<R>(), id).map(Err);
    }
    let saved = json!({ "type": "text", "text": format!("Saved {} #{id}.", one::<R>()) });

    Ok(Ok(match record_block::<R>(user, id).await? {
        Ok(block) => vec![saved, block],
        Err(_) => vec![saved],
    }))
}

async fn remove<R: Resource>(
    user: &R::User,
    arguments: &Map<String, Value>,
) -> laravel::Result<ToolOutcome>
where
    u64: ComparableTo<<R::Model as Model>::Key>,
{
    let id = match required_id(arguments) {
        Ok(id) => id,
        Err(failure) => return Ok(Err(failure)),
    };
    if let Err(error) = destroy::<R>(user, id).await {
        return failure_of(error, &one::<R>(), id).map(Err);
    }

    Ok(Ok(vec![
        json!({ "type": "text", "text": format!("Deleted {} #{id}.", one::<R>()) }),
    ]))
}

async fn act<R: Resource>(
    user: &R::User,
    key: &str,
    arguments: Map<String, Value>,
) -> laravel::Result<ToolOutcome>
where
    u64: ComparableTo<<R::Model as Model>::Key>,
{
    match run_action::<R>(user, key, arguments).await {
        Ok(toast) => Ok(Ok(vec![
            json!({ "type": "text", "text": toast.unwrap_or_default() }),
        ])),
        Err(error) => failure_of(error, &one::<R>(), 0).map(Err),
    }
}
