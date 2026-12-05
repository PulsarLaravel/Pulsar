use laravel::auth::Authenticatable;
use laravel::validation::InvalidInput;
use serde_json::{Map, Value, json};

use crate::field::Field;
use crate::mcp::{INVALID_PARAMS, RpcFailure, arguments_of};
use crate::resource::Registry;
use std::sync::Arc;

use crate::resource::ErasedResource;
use crate::tool::{CustomTools, ErasedTool};

pub enum ToolKind {
    Search,
    Get,
    Create,
    Update,
    Delete,
    Action(&'static str),
}

pub struct ToolSpec {
    pub name: String,
    pub title: String,
    pub description: String,
    pub read_only: bool,
    pub destructive: bool,
    pub kind: ToolKind,
}

pub struct ToolFailure {
    pub message: String,
    pub errors: Map<String, Value>,
}

impl ToolFailure {
    pub(crate) fn invalid(field: &str, message: impl Into<String>) -> Self {
        let mut errors = Map::new();
        errors.insert(field.to_owned(), json!([message.into()]));

        Self {
            message: "The given data was invalid.".to_owned(),
            errors,
        }
    }

    pub(crate) fn unauthorized() -> Self {
        Self {
            message: "This action is unauthorized.".to_owned(),
            errors: Map::new(),
        }
    }
}

pub type ToolOutcome = Result<Vec<Value>, ToolFailure>;

pub(crate) fn failure_of(
    error: laravel::Error,
    singular: &str,
    id: u64,
) -> laravel::Result<ToolFailure> {
    if let Some(invalid) = error.downcast_ref::<InvalidInput>() {
        let errors: Map<String, Value> = invalid
            .errors()
            .iter()
            .map(|(field, messages)| (field.clone(), json!(messages)))
            .collect();

        return Ok(ToolFailure {
            message: "The given data was invalid.".to_owned(),
            errors,
        });
    }
    match error.status().as_u16() {
        403 => Ok(ToolFailure::unauthorized()),
        404 => Ok(ToolFailure {
            message: format!("No {singular} has the id {id}."),
            errors: Map::new(),
        }),
        _ => Err(error),
    }
}

pub(crate) fn tool_name(key: &str) -> String {
    key.replace('-', "_")
}

pub(crate) fn with_article(word: &str) -> String {
    match word.starts_with(['a', 'e', 'i', 'o', 'u']) {
        true => format!("an {word}"),
        false => format!("a {word}"),
    }
}

pub(crate) fn whole_argument(
    arguments: &Map<String, Value>,
    name: &str,
) -> Result<Option<i64>, ToolFailure> {
    let value = match arguments.get(name) {
        None | Some(Value::Null) => return Ok(None),
        Some(value) => value,
    };
    let whole = value.as_i64().or_else(|| {
        value
            .as_f64()
            .filter(|number| number.fract() == 0.0 && number.abs() <= 9_007_199_254_740_992.0)
            .map(|number| number as i64)
    });

    whole.map(Some).ok_or_else(|| {
        ToolFailure::invalid(name, format!("The {name} field must be a whole number."))
    })
}

pub(crate) fn required_id(arguments: &Map<String, Value>) -> Result<u64, ToolFailure> {
    match whole_argument(arguments, "id")? {
        Some(id) => Ok(u64::try_from(id).unwrap_or(0)),
        None => Err(ToolFailure::invalid("id", "The id field is required.")),
    }
}

pub(crate) fn object_schema(properties: Map<String, Value>, required: Vec<String>) -> Value {
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

async fn translations_schema<M: laravel::model::Model, U: Clone>(
    field: &Field<M, U>,
    user: &U,
    singular: &(dyn Fn(&str) -> String + Sync),
) -> laravel::Result<Option<Value>> {
    let inner = untranslated_schema(field, user, singular).await?;
    let Some(inner) = inner else {
        return Ok(None);
    };
    let properties: Map<String, Value> = field
        .locale_list()
        .iter()
        .map(|locale| ((*locale).to_owned(), inner.clone()))
        .collect();

    Ok(Some(json!({
        "description": field.label,
        "type": "object",
        "properties": properties,
        "additionalProperties": false,
    })))
}

pub(crate) async fn field_schema<M: laravel::model::Model, U: Clone>(
    field: &Field<M, U>,
    user: &U,
    singular: &(dyn Fn(&str) -> String + Sync),
) -> laravel::Result<Option<Value>> {
    if field.translator().is_some() {
        return translations_schema(field, user, singular).await;
    }

    untranslated_schema(field, user, singular).await
}

async fn untranslated_schema<M: laravel::model::Model, U: Clone>(
    field: &Field<M, U>,
    user: &U,
    singular: &(dyn Fn(&str) -> String + Sync),
) -> laravel::Result<Option<Value>> {
    let mut schema = Map::new();
    schema.insert("description".to_owned(), json!(field.label));
    let (min, max) = field.bounds();
    match field.component() {
        "text" | "markdown" => {
            schema.insert("type".to_owned(), json!("string"));
            if let Some(max) = max {
                schema.insert("maxLength".to_owned(), json!(max));
            }
            if let Some(min) = min {
                schema.insert("minLength".to_owned(), json!(min));
            }
        }
        "url" => {
            schema.insert("type".to_owned(), json!("string"));
            schema.insert("format".to_owned(), json!("uri"));
            if let Some(max) = max {
                schema.insert("maxLength".to_owned(), json!(max));
            }
        }
        "color" => {
            schema.insert("type".to_owned(), json!("string"));
            schema.insert("pattern".to_owned(), json!("^#[0-9a-fA-F]{6}$"));
        }
        "number" => {
            schema.insert("type".to_owned(), json!("integer"));
            if let Some(min) = min {
                schema.insert("minimum".to_owned(), json!(min));
            }
            if let Some(max) = max {
                schema.insert("maximum".to_owned(), json!(max));
            }
        }
        "decimal" => {
            schema.insert("type".to_owned(), json!("string"));
            schema.insert("pattern".to_owned(), json!("^-?[0-9]+(\\.[0-9]+)?$"));
        }
        "date" => {
            schema.insert("type".to_owned(), json!("string"));
            schema.insert("format".to_owned(), json!("date"));
        }
        "select" => {
            schema.insert("type".to_owned(), json!("string"));
            let values: Vec<Value> = field
                .choices(user)
                .await?
                .into_iter()
                .map(|option| option.value)
                .collect();
            schema.insert("enum".to_owned(), Value::Array(values));
        }
        "belongs_to" => {
            schema.insert("type".to_owned(), json!("integer"));
            let related = singular(field.related_key().unwrap_or_default());
            schema.insert(
                "description".to_owned(),
                json!(format!("The id of {}.", with_article(&related))),
            );
        }
        "tags" | "checklist" => {
            schema.insert("type".to_owned(), json!("array"));
            schema.insert("items".to_owned(), json!({ "type": "string" }));
        }
        _ => return Ok(None),
    }

    Ok(Some(Value::Object(schema)))
}

pub(crate) fn includes_component(component: &str) -> bool {
    matches!(
        component,
        "text"
            | "markdown"
            | "color"
            | "number"
            | "decimal"
            | "date"
            | "select"
            | "belongs_to"
            | "tags"
            | "checklist"
    )
}

pub(crate) async fn field_properties<M: laravel::model::Model, U: Clone>(
    fields: &[Field<M, U>],
    user: &U,
    singular: &(dyn Fn(&str) -> String + Sync),
) -> laravel::Result<(Map<String, Value>, Vec<String>)> {
    let mut properties = Map::new();
    let mut required = Vec::new();
    for field in fields.iter().filter(|field| field.is_editable()) {
        let Some(schema) = field_schema(field, user, singular).await? else {
            continue;
        };
        properties.insert(field.attribute.to_owned(), schema);
        if field.is_required() {
            required.push(field.attribute.to_owned());
        }
    }

    Ok((properties, required))
}

fn singular_of<U>(resources: &Registry<U>) -> impl Fn(&str) -> String + Sync + '_ {
    move |key: &str| {
        resources.find(key).map_or_else(
            || key.to_owned(),
            |resource| resource.singular_label().to_lowercase(),
        )
    }
}

pub(crate) async fn list<U: Authenticatable>(
    resources: &Registry<U>,
    custom: &CustomTools<U>,
    user: &U,
) -> laravel::Result<Vec<Value>> {
    let singular = singular_of(resources);
    let mut listed = Vec::new();
    for resource in resources.iter() {
        for spec in resource.tools() {
            if !resource.tool_listed(user, &spec.kind).await? {
                continue;
            }
            let schema = resource.tool_schema(user, &spec.kind, &singular).await?;
            listed.push(json!({
                "name": spec.name,
                "title": spec.title,
                "description": spec.description,
                "inputSchema": schema,
                "annotations": { "readOnlyHint": spec.read_only, "destructiveHint": spec.destructive },
            }));
        }
    }

    for tool in &custom.0 {
        if tool.listed(user).await? {
            listed.push(tool.describe());
        }
    }

    Ok(listed)
}

pub(crate) async fn call<U: Authenticatable>(
    resources: &Registry<U>,
    custom: &CustomTools<U>,
    user: &U,
    params: &Value,
) -> laravel::Result<Result<Value, RpcFailure>> {
    let (name, arguments) = match arguments_of(params) {
        Ok(found) => found,
        Err(failure) => return Ok(Err(failure)),
    };
    for resource in resources.iter() {
        for spec in resource.tools() {
            if spec.name != name {
                continue;
            }
            crate::teams::enter_tool("mcp", &spec.name);
            if !resource.tool_listed(user, &spec.kind).await? {
                return Ok(Ok(failed(ToolFailure::unauthorized())));
            }
            let outcome = resource.tool_call(user, &spec.kind, arguments).await?;

            return Ok(Ok(match outcome {
                Ok(blocks) => result(blocks, false),
                Err(failure) => failed(failure),
            }));
        }
    }

    for tool in &custom.0 {
        if tool.name() != name {
            continue;
        }
        crate::teams::enter_tool("mcp", tool.name());
        if !tool.listed(user).await? {
            return Ok(Ok(failed(ToolFailure::unauthorized())));
        }

        return Ok(Ok(match tool.call(user, arguments).await? {
            Ok(blocks) => result(blocks, false),
            Err(failure) => failed(failure),
        }));
    }

    Ok(Err(RpcFailure::new(
        INVALID_PARAMS,
        format!("Unknown tool \"{name}\"."),
    )))
}

fn failed(failure: ToolFailure) -> Value {
    result(
        vec![json!({ "type": "error", "message": failure.message, "errors": failure.errors })],
        true,
    )
}

pub(crate) fn result(blocks: Vec<Value>, failed: bool) -> Value {
    let text = Value::Array(blocks.clone()).to_string();

    json!({
        "content": [{ "type": "text", "text": text }],
        "structuredContent": { "blocks": blocks },
        "isError": failed,
    })
}

pub(crate) enum Found<U> {
    Resource(Arc<dyn ErasedResource<U>>, ToolSpec),
    Custom(Arc<dyn ErasedTool<U>>),
}

impl<U: Authenticatable> Found<U> {
    pub(crate) fn title(&self) -> String {
        match self {
            Self::Resource(_, spec) => spec.title.clone(),
            Self::Custom(tool) => tool.title().to_owned(),
        }
    }

    pub(crate) fn read_only(&self) -> bool {
        match self {
            Self::Resource(_, spec) => spec.read_only,
            Self::Custom(tool) => tool.read_only(),
        }
    }

    async fn listed(&self, user: &U) -> laravel::Result<bool> {
        match self {
            Self::Resource(resource, spec) => resource.tool_listed(user, &spec.kind).await,
            Self::Custom(tool) => tool.listed(user).await,
        }
    }

    pub(crate) async fn execute(
        &self,
        user: &U,
        arguments: Map<String, Value>,
    ) -> laravel::Result<(Vec<Value>, bool)> {
        if !self.listed(user).await? {
            return Ok((failure_blocks(ToolFailure::unauthorized().message), true));
        }
        let outcome = match self {
            Self::Resource(resource, spec) => {
                resource.tool_call(user, &spec.kind, arguments).await?
            }
            Self::Custom(tool) => tool.call(user, arguments).await?,
        };

        Ok(match outcome {
            Ok(blocks) => (blocks, false),
            Err(failure) => (
                vec![
                    json!({ "type": "error", "message": failure.message, "errors": failure.errors }),
                ],
                true,
            ),
        })
    }
}

pub(crate) fn failure_blocks(message: String) -> Vec<Value> {
    vec![json!({ "type": "error", "message": message, "errors": {} })]
}

pub(crate) fn find<U: Authenticatable>(
    resources: &Registry<U>,
    custom: &CustomTools<U>,
    name: &str,
) -> Option<Found<U>> {
    for resource in resources.iter() {
        if let Some(spec) = resource.tools().into_iter().find(|spec| spec.name == name) {
            return Some(Found::Resource(resource.clone(), spec));
        }
    }

    custom
        .0
        .iter()
        .find(|tool| tool.name() == name)
        .map(|tool| Found::Custom(tool.clone()))
}

pub(crate) async fn ai_tools<U: Authenticatable>(
    resources: &Registry<U>,
    custom: &CustomTools<U>,
    user: &U,
) -> laravel::Result<Vec<Value>> {
    Ok(list(resources, custom, user)
        .await?
        .into_iter()
        .map(|tool| json!({ "name": tool["name"], "description": tool["description"], "input_schema": tool["inputSchema"] }))
        .collect())
}

pub(crate) async fn featured<U: Authenticatable>(
    resources: &Registry<U>,
    custom: &CustomTools<U>,
    user: &U,
    key: &str,
) -> laravel::Result<Vec<String>> {
    let mut names = Vec::new();
    if let Some(resource) = resources.find(key) {
        for spec in resource.tools() {
            if resource.tool_listed(user, &spec.kind).await? {
                names.push(spec.name);
            }
        }
    }
    for tool in &custom.0 {
        if tool.features().contains(&key) && tool.listed(user).await? {
            names.push(tool.name().to_owned());
        }
    }

    Ok(names)
}
