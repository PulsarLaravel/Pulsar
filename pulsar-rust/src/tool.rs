use std::collections::HashMap;
use std::future::Future;
use std::marker::PhantomData;
use std::sync::Arc;

use laravel::auth::Authenticatable;
use laravel::model::{ComparableTo, Model};
use laravel::time::civil::Date;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

use crate::resource::{BoxFuture, Resource};
use crate::schema::{Kind, Object};
use crate::tools::{ToolFailure, ToolKind, ToolOutcome};

pub trait Tool: Send + Sync + 'static {
    type User: Authenticatable;
    type Input: DeserializeOwned + Send + 'static;

    const NAME: &'static str;
    const TITLE: &'static str;
    const DESCRIPTION: &'static str;
    const READ_ONLY: bool = false;

    fn features() -> Vec<&'static str> {
        Vec::new()
    }

    fn schema() -> Object;

    fn can(_user: &Self::User) -> impl Future<Output = laravel::Result<bool>> + Send {
        async { Ok(true) }
    }

    fn handle(
        user: Self::User,
        input: Self::Input,
    ) -> impl Future<Output = laravel::Result<Vec<Value>>> + Send;
}

pub trait ErasedTool<U>: Send + Sync {
    fn name(&self) -> &'static str;

    fn title(&self) -> &'static str;

    fn read_only(&self) -> bool;

    fn features(&self) -> Vec<&'static str>;

    fn describe(&self) -> Value;

    fn listed<'a>(&'a self, user: &'a U) -> BoxFuture<'a, laravel::Result<bool>>;

    fn call<'a>(
        &'a self,
        user: &'a U,
        arguments: Map<String, Value>,
    ) -> BoxFuture<'a, laravel::Result<ToolOutcome>>;
}

pub(crate) struct Entry<T>(PhantomData<fn() -> T>);

impl<T> Entry<T> {
    pub(crate) fn new() -> Self {
        Self(PhantomData)
    }
}

pub(crate) struct CustomTools<U>(pub Vec<Arc<dyn ErasedTool<U>>>);

impl<T: Tool> ErasedTool<T::User> for Entry<T> {
    fn name(&self) -> &'static str {
        T::NAME
    }

    fn title(&self) -> &'static str {
        T::TITLE
    }

    fn read_only(&self) -> bool {
        T::READ_ONLY
    }

    fn features(&self) -> Vec<&'static str> {
        T::features()
    }

    fn describe(&self) -> Value {
        json!({
            "name": T::NAME,
            "title": T::TITLE,
            "description": T::DESCRIPTION,
            "inputSchema": T::schema().to_value(),
            "annotations": { "readOnlyHint": T::READ_ONLY, "destructiveHint": false },
        })
    }

    fn listed<'a>(&'a self, user: &'a T::User) -> BoxFuture<'a, laravel::Result<bool>> {
        Box::pin(async move {
            if !T::can(user).await? {
                return Ok(false);
            }

            crate::teams::tool_allowed(user, T::NAME).await
        })
    }

    fn call<'a>(
        &'a self,
        user: &'a T::User,
        arguments: Map<String, Value>,
    ) -> BoxFuture<'a, laravel::Result<ToolOutcome>> {
        Box::pin(async move {
            let input = match decode::<T::Input>(&T::schema(), arguments) {
                Ok(input) => input,
                Err(failure) => return Ok(Err(failure)),
            };

            T::handle(user.clone(), input).await.map(Ok)
        })
    }
}

fn fits(kind: Kind, value: &Value) -> bool {
    match kind {
        Kind::String => value.is_string(),
        Kind::Integer => {
            value.as_i64().is_some() || value.as_f64().is_some_and(|number| number.fract() == 0.0)
        }
        Kind::Number => value.is_number(),
        Kind::Boolean => value.is_boolean(),
        Kind::Date => serde_json::from_value::<Date>(value.clone()).is_ok(),
    }
}

fn decode<Input: DeserializeOwned>(
    schema: &Object,
    arguments: Map<String, Value>,
) -> Result<Input, ToolFailure> {
    let mut errors = Map::new();
    let mut known = Map::new();
    for property in &schema.properties {
        match arguments.get(property.name) {
            None | Some(Value::Null) => {
                if property.required {
                    errors.insert(
                        property.name.to_owned(),
                        json!([format!("The {} field is required.", property.name)]),
                    );
                }
            }
            Some(value) if !fits(property.kind, value) => {
                errors.insert(
                    property.name.to_owned(),
                    json!([format!("The {} field is invalid.", property.name)]),
                );
            }
            Some(value) => {
                known.insert(property.name.to_owned(), value.clone());
            }
        }
    }
    if !errors.is_empty() {
        return Err(ToolFailure {
            message: "The given data was invalid.".to_owned(),
            errors,
        });
    }

    serde_json::from_value(Value::Object(known)).map_err(|_| ToolFailure {
        message: "The given data was invalid.".to_owned(),
        errors: Map::new(),
    })
}

pub fn text(text: impl Into<String>) -> Value {
    json!({ "type": "text", "text": text.into() })
}

pub async fn search_records<R: Resource>(
    user: &R::User,
    search: &str,
    filters: &[(&str, String)],
    page: u64,
) -> laravel::Result<Value>
where
    u64: ComparableTo<<R::Model as Model>::Key>,
{
    let filters: HashMap<&str, &String> =
        filters.iter().map(|(name, value)| (*name, value)).collect();
    let mut arguments = Map::new();
    arguments.insert("search".to_owned(), json!(search));
    arguments.insert("page".to_owned(), json!(page));
    arguments.insert("filters".to_owned(), json!(filters));
    match crate::resource::tool_call::<R>(user, &ToolKind::Search, arguments).await? {
        Ok(mut blocks) => Ok(blocks.remove(0)),
        Err(failure) => Err(laravel::Error::msg(failure.message)),
    }
}

pub fn validate_tool_names(resource_tools: &[&str], custom: &[&str]) -> Result<(), String> {
    let mut seen: Vec<&str> = resource_tools.to_vec();
    for name in custom {
        let mut characters = name.chars();
        let valid = name.len() <= 64
            && characters
                .next()
                .is_some_and(|first| first.is_ascii_lowercase())
            && characters.all(|character| {
                character.is_ascii_lowercase() || character.is_ascii_digit() || character == '_'
            });
        if !valid {
            return Err(format!(
                "panel: tool name {name:?} must match ^[a-z][a-z0-9_]{{0,63}}$"
            ));
        }
        if seen.contains(name) {
            return Err(format!("panel: two tools use the name {name:?}"));
        }
        seen.push(name);
    }

    Ok(())
}
