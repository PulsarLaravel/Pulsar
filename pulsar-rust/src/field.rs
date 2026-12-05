use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use laravel::db::{IntoExpr, Values};
use laravel::model::{Column, Model};
use laravel::time::civil::Date;
use laravel::time::{Dates, Timestamp};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

pub struct SelectOption {
    pub value: Value,
    pub label: String,
}

pub type Lookup<U> = for<'a> fn(
    &'a U,
) -> Pin<
    Box<dyn Future<Output = laravel::Result<Vec<SelectOption>>> + Send + 'a>,
>;

type Reader<M> = Arc<dyn Fn(&M) -> Value + Send + Sync>;
#[derive(Debug)]
pub struct WrongType;

type Writer = Arc<dyn Fn(Values, Value) -> Result<Values, WrongType> + Send + Sync>;

pub struct Field<M, U> {
    pub attribute: &'static str,
    label: &'static str,
    component: &'static str,
    required: bool,
    min: Option<i64>,
    max: Option<i64>,
    suffix: Option<&'static str>,
    grouped: bool,
    unique: bool,
    searchable: bool,
    hide_index: bool,
    hide_detail: bool,
    hide_form: bool,
    lookup: Option<Lookup<U>>,
    read: Reader<M>,
    write: Writer,
    messages: Vec<(&'static str, &'static str)>,
}

impl<M: Model, U> Field<M, U> {
    pub fn text(label: &'static str, column: Column<M, String>) -> Self {
        Self::bind(label, "text", column)
    }

    pub fn number(label: &'static str, column: Column<M, i64>) -> Self {
        Self::bind(label, "number", column)
    }

    pub fn select<T>(label: &'static str, column: Column<M, T>, lookup: Lookup<U>) -> Self
    where
        T: Serialize + DeserializeOwned + IntoExpr + Send + Sync + 'static,
        Column<M, T>: Copy + Send + Sync + 'static,
    {
        let mut field = Self::bind(label, "select", column);
        field.lookup = Some(lookup);

        field
    }

    pub fn date(label: &'static str, column: Column<M, Date>) -> Self
    where
        Column<M, Date>: Copy + Send + Sync + 'static,
    {
        Self::bind(label, "date", column)
    }

    pub fn datetime(label: &'static str, column: Column<M, Timestamp>) -> Self
    where
        Column<M, Timestamp>: Copy + Send + Sync + 'static,
    {
        let mut field = Self::bind(label, "datetime", column);
        field.hide_form = true;
        field.read = Arc::new(move |model: &M| {
            let timestamp: Timestamp = *column.get(model);

            json!(timestamp.format("%Y-%m-%dT%H:%M:%SZ"))
        });

        field
    }

    fn bind<T>(label: &'static str, component: &'static str, column: Column<M, T>) -> Self
    where
        T: Serialize + DeserializeOwned + IntoExpr + Send + Sync + 'static,
        Column<M, T>: Copy + Send + Sync + 'static,
    {
        let attribute = column.name();

        Self {
            attribute,
            label,
            component,
            required: false,
            min: None,
            max: None,
            suffix: None,
            grouped: false,
            unique: false,
            searchable: false,
            hide_index: false,
            hide_detail: false,
            hide_form: false,
            lookup: None,
            read: Arc::new(move |model: &M| {
                serde_json::to_value(column.get(model)).unwrap_or(Value::Null)
            }),
            write: Arc::new(move |values: Values, value: Value| {
                let typed: T = serde_json::from_value(value).map_err(|_| WrongType)?;

                Ok(values.set(attribute, typed))
            }),
            messages: Vec::new(),
        }
    }

    pub fn required(mut self) -> Self {
        self.required = true;

        self
    }

    pub fn min(mut self, min: i64) -> Self {
        self.min = Some(min);

        self
    }

    pub fn max(mut self, max: i64) -> Self {
        self.max = Some(max);

        self
    }

    pub fn suffix(mut self, suffix: &'static str) -> Self {
        self.suffix = Some(suffix);

        self
    }

    pub fn grouped(mut self) -> Self {
        self.grouped = true;

        self
    }

    pub fn unique(mut self) -> Self {
        self.unique = true;

        self
    }

    pub fn searchable(mut self) -> Self {
        self.searchable = true;

        self
    }

    pub fn hide_from_index(mut self) -> Self {
        self.hide_index = true;

        self
    }

    pub fn hide_from_detail(mut self) -> Self {
        self.hide_detail = true;

        self
    }

    pub fn hide_from_form(mut self) -> Self {
        self.hide_form = true;

        self
    }

    pub fn is_searchable(&self) -> bool {
        self.searchable
    }

    pub fn is_required(&self) -> bool {
        self.required
    }

    pub fn is_unique(&self) -> bool {
        self.unique
    }

    pub fn is_select(&self) -> bool {
        self.component == "select"
    }

    pub fn messages<const N: usize>(mut self, messages: [(&'static str, &'static str); N]) -> Self {
        self.messages.extend(messages);

        self
    }

    fn message(&self, rule: &str, fallback: &str, replacements: &[(&str, String)]) -> String {
        let template = self
            .messages
            .iter()
            .find(|(key, _)| *key == rule)
            .map_or(fallback, |(_, text)| text);
        let mut message = template.replace(":attribute", &self.label.to_lowercase());
        for (name, value) in replacements {
            message = message.replace(name, value);
        }

        message
    }

    pub fn required_message(&self) -> String {
        self.message("required", "The :attribute field is required.", &[])
    }

    pub fn type_message(&self) -> String {
        self.message(
            "type",
            "The :attribute field must be a :kind.",
            &[(":kind", expected_kind(self.component).to_owned())],
        )
    }

    pub fn bounds_message(&self, value: &Value) -> Option<String> {
        if self.component == "text" {
            let length = value.as_str()?.chars().count() as i64;

            return self.max.filter(|max| length > *max).map(|max| {
                self.message(
                    "max",
                    "The :attribute field must not be longer than :max characters.",
                    &[(":max", max.to_string())],
                )
            });
        }
        let number = value.as_i64()?;
        if let Some(min) = self.min.filter(|min| number < *min) {
            return Some(self.message(
                "min",
                "The :attribute field must be at least :min.",
                &[(":min", min.to_string())],
            ));
        }

        self.max.filter(|max| number > *max).map(|max| {
            self.message(
                "max",
                "The :attribute field must not be greater than :max.",
                &[(":max", max.to_string())],
            )
        })
    }

    pub async fn allows_option(&self, user: &U, value: &Value) -> laravel::Result<bool> {
        let Some(lookup) = self.lookup else {
            return Ok(true);
        };

        Ok(lookup(user)
            .await?
            .iter()
            .any(|option| option.value == *value))
    }

    pub fn selected_message(&self) -> String {
        self.message("selected", "The selected :attribute is invalid.", &[])
    }

    pub fn taken_message(&self) -> String {
        self.message("unique", "The :attribute has already been taken.", &[])
    }

    pub fn is_editable(&self) -> bool {
        !self.hide_form && self.component != "datetime"
    }

    pub fn shows_on(&self, view: View) -> bool {
        match view {
            View::Index => !self.hide_index,
            View::Detail => !self.hide_detail,
            View::Form => !self.hide_form,
        }
    }

    pub fn value(&self, model: &M) -> Value {
        (self.read)(model)
    }

    pub fn write(&self, values: Values, value: Value) -> Result<Values, WrongType> {
        (self.write)(values, value)
    }

    pub async fn descriptor(&self, user: &U) -> laravel::Result<Value> {
        let mut descriptor = json!({
            "attribute": self.attribute,
            "label": self.label,
            "component": self.component,
            "required": self.required,
            "visibility": {
                "index": !self.hide_index,
                "detail": !self.hide_detail,
                "form": !self.hide_form,
            },
        });
        let object = descriptor
            .as_object_mut()
            .expect("the descriptor is an object");

        if let Some(min) = self.min {
            object.insert("min".into(), json!(min));
        }
        if let Some(max) = self.max {
            object.insert("max".into(), json!(max));
        }
        if let Some(suffix) = self.suffix {
            object.insert("suffix".into(), json!(suffix));
        }
        if self.grouped {
            object.insert("grouped".into(), json!(true));
        }
        if let Some(lookup) = self.lookup {
            let options = lookup(user).await?;
            let options: Vec<Value> = options
                .into_iter()
                .map(|option| json!({ "value": option.value, "label": option.label }))
                .collect();
            object.insert("options".into(), Value::Array(options));
        }

        Ok(descriptor)
    }
}

fn expected_kind(component: &str) -> &'static str {
    match component {
        "number" => "whole number",
        "date" => "date",
        _ => "text value",
    }
}

#[derive(Clone, Copy)]
pub enum View {
    Index,
    Detail,
    Form,
}

pub fn searchable_condition<M: Model, U>(
    fields: &[Field<M, U>],
    term: &str,
) -> Option<laravel::db::Condition> {
    let mut condition: Option<laravel::db::Condition> = None;
    for field in fields.iter().filter(|field| field.is_searchable()) {
        let next = laravel::db::col(field.attribute).contains(term);
        condition = Some(match condition {
            Some(previous) => previous | next,
            None => next,
        });
    }

    condition
}
