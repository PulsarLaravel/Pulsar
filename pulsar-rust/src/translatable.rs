use std::sync::Arc;

use laravel::db::Json;
use laravel::model::{Column, Model};
use serde_json::Value;
use spatie_translatable::{Translatable, get_translation_from_value};

use crate::field::{Field, Translate};

pub fn text<M: Model, U>(label: &'static str, column: Column<M, Json<Value>>) -> Field<M, U>
where
    Column<M, Json<Value>>: Copy + Send + Sync + 'static,
{
    Field::translatable_column(label, "text", column, display())
}

pub fn markdown<M: Model, U>(label: &'static str, column: Column<M, Json<Value>>) -> Field<M, U>
where
    Column<M, Json<Value>>: Copy + Send + Sync + 'static,
{
    Field::translatable_column(label, "markdown", column, display())
}

fn display() -> Translate {
    Arc::new(|stored: Value| {
        Box::pin(async move {
            let settings = laravel::resolve::<Translatable>().await?;
            let shown = get_translation_from_value(&stored, &settings.locale, true, &settings)
                .map_err(|error| laravel::Error::msg(error.to_string()))?;

            Ok(shown)
        })
    })
}
