use std::future::Future;
use std::sync::Arc;

use laravel::auth::Authenticatable;
use laravel::db::{Builder, IntoExpr, Values};
use laravel::model::{Column, ComparableTo, Model};
use laravel::validation::InvalidInput;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

type Reader<M> = Arc<dyn Fn(&M) -> Value + Send + Sync>;
type Writer = Arc<dyn Fn(Values, Value) -> Result<Values, String> + Send + Sync>;

pub struct Field<M> {
    pub attribute: &'static str,
    pub label: &'static str,
    pub kind: &'static str,
    read: Reader<M>,
    write: Writer,
}

impl<M: Model> Field<M> {
    pub fn text(label: &'static str, column: Column<M, String>) -> Self {
        Self::bind(label, "text", column)
    }

    pub fn number(label: &'static str, column: Column<M, i64>) -> Self {
        Self::bind(label, "number", column)
    }

    fn bind<T>(label: &'static str, kind: &'static str, column: Column<M, T>) -> Self
    where
        T: Serialize + DeserializeOwned + IntoExpr + Send + Sync + 'static,
        Column<M, T>: Copy + Send + Sync + 'static,
    {
        let attribute = column.name();
        Self {
            attribute,
            label,
            kind,
            read: Arc::new(move |model: &M| {
                serde_json::to_value(column.get(model)).unwrap_or(Value::Null)
            }),
            write: Arc::new(move |values: Values, value: Value| {
                let typed: T = serde_json::from_value(value)
                    .map_err(|_| format!("The {label} field must be {kind}."))?;
                Ok(values.set(attribute, typed))
            }),
        }
    }
}

pub trait Resource {
    type Model: Model;
    type User: Authenticatable;

    fn name() -> &'static str;

    fn fields() -> Vec<Field<Self::Model>>;

    fn query() -> Builder<Self::Model>;

    fn authorize_view(
        user: &Self::User,
        model: &Self::Model,
    ) -> impl Future<Output = laravel::Result<()>> + Send;

    fn authorize_update(
        user: &Self::User,
        model: &Self::Model,
    ) -> impl Future<Output = laravel::Result<()>> + Send;
}

pub async fn read<R: Resource>(as_user: &R::User, id: u64) -> laravel::Result<Value>
where
    u64: ComparableTo<<R::Model as Model>::Key>,
{
    let model = R::query().find_or_fail(id).await?;
    R::authorize_view(as_user, &model).await?;

    let read: Map<String, Value> = R::fields()
        .iter()
        .map(|field| (field.attribute.to_owned(), (field.read)(&model)))
        .collect();

    Ok(Value::Object(read))
}

pub async fn update<R: Resource>(
    as_user: &R::User,
    id: u64,
    values: Map<String, Value>,
) -> laravel::Result<()>
where
    u64: ComparableTo<<R::Model as Model>::Key>,
{
    let fields = R::fields();
    let mut errors = InvalidInput::new();
    let mut assignments = Values::new();

    for (attribute, value) in values {
        let Some(field) = fields.iter().find(|field| field.attribute == attribute) else {
            errors.add(
                attribute.clone(),
                format!("{} has no editable field \"{attribute}\".", R::name()),
            );
            continue;
        };
        match (field.write)(assignments.clone(), value) {
            Ok(next) => assignments = next,
            Err(message) => {
                errors.add(attribute, message);
            }
        }
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }

    let model = R::query().find_or_fail(id).await?;
    R::authorize_update(as_user, &model).await?;

    R::query()
        .filter(<R::Model as Model>::META.key.eq(id))
        .update_values(assignments)
        .await?;

    Ok(())
}
