use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use laravel::db::sqlx::AssertSqlSafe;
use laravel::db::{Condition, Driver, IntoExpr, Values};
use laravel::model::ComparableTo;
use laravel::model::{Column, Model};
use laravel::numeric::Decimal;
use laravel::time::civil::Date;
use laravel::time::{Dates, Timestamp};
use laravel_database::db::BuilderInternals;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

use crate::filter::{Filter, variant_options};
use crate::relations::{Children, MorphColumns, MorphTarget, OptionsLookup, Relation};
use crate::resource::{BoxFuture, Resource};

#[derive(Clone)]
pub struct SelectOption {
    pub value: Value,
    pub label: String,
    pub group: Option<String>,
}

impl SelectOption {
    pub fn new(value: Value, label: impl Into<String>) -> Self {
        Self {
            value,
            label: label.into(),
            group: None,
        }
    }

    pub fn group(mut self, group: impl Into<String>) -> Self {
        self.group = Some(group.into());

        self
    }

    pub(crate) fn describe(&self) -> Value {
        let mut described = json!({ "value": self.value, "label": self.label });
        if let Some(group) = &self.group {
            described["group"] = json!(group);
        }

        described
    }
}

type ChecklistOptions<U> =
    Arc<dyn Fn(U) -> BoxFuture<'static, laravel::Result<Vec<SelectOption>>> + Send + Sync>;

type ChecklistLoad<M, U> =
    Arc<dyn Fn(U, M) -> BoxFuture<'static, laravel::Result<Vec<Value>>> + Send + Sync>;

type ChecklistSave<M, U> =
    Arc<dyn Fn(U, M, Vec<Value>) -> BoxFuture<'static, laravel::Result<()>> + Send + Sync>;

type Rule = Arc<dyn Fn(&Value) -> Option<String> + Send + Sync>;

pub(crate) type Translate =
    Arc<dyn Fn(Value) -> BoxFuture<'static, laravel::Result<Value>> + Send + Sync>;

type Resolve<M, U> = Arc<dyn Fn(U, M) -> BoxFuture<'static, laravel::Result<Value>> + Send + Sync>;

const MAX_TAGS: usize = 20;

const MAX_TAG_LENGTH: usize = 50;

pub(crate) struct Checklist<M, U> {
    pub options: ChecklistOptions<U>,
    pub load: ChecklistLoad<M, U>,
    pub save: ChecklistSave<M, U>,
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

type Equals = Arc<dyn Fn(Value) -> Option<Condition> + Send + Sync>;

pub struct Field<M, U> {
    pub attribute: &'static str,
    pub(crate) label: &'static str,
    component: &'static str,
    required: bool,
    min: Option<i64>,
    max: Option<i64>,
    suffix: Option<&'static str>,
    grouped: bool,
    unique: bool,
    searchable: bool,
    unsortable: bool,
    hide_index: bool,
    hide_detail: bool,
    hide_form: bool,
    lookup: Option<Lookup<U>>,
    variants: Vec<(&'static str, &'static str)>,
    places: Option<u32>,
    min_decimal: Option<Decimal>,
    max_decimal: Option<Decimal>,
    relation: Option<Relation<U>>,
    children: Option<Children<U>>,
    morph: Option<MorphColumns<M, U>>,
    read: Reader<M>,
    write: Writer,
    messages: Vec<(&'static str, &'static str)>,
    filterable: bool,
    equals: Equals,
    checklist: Option<Checklist<M, U>>,
    media: Option<crate::media::MediaParts<M, U>>,
    computed: bool,
    resolve: Option<Resolve<M, U>>,
    link_text: Option<&'static str>,
    locales: Vec<&'static str>,
    translate: Option<Translate>,
    rules: Vec<Rule>,
    parent: bool,
    collapsed: bool,
    tab: Option<&'static str>,
}

pub trait TimestampValue: Serialize + DeserializeOwned + IntoExpr + Send + Sync + 'static {
    fn moment(&self) -> Option<Timestamp>;
}

impl TimestampValue for Timestamp {
    fn moment(&self) -> Option<Timestamp> {
        Some(*self)
    }
}

impl TimestampValue for Option<Timestamp> {
    fn moment(&self) -> Option<Timestamp> {
        *self
    }
}

pub trait TextValue: Serialize + DeserializeOwned + IntoExpr + Send + Sync + 'static {}

impl TextValue for String {}

impl TextValue for Option<String> {}

impl<M: Model, U> Field<M, U> {
    pub fn text<T: TextValue>(label: &'static str, column: Column<M, T>) -> Self
    where
        Column<M, T>: Copy + Send + Sync + 'static,
    {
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

    pub fn datetime<T: TimestampValue>(label: &'static str, column: Column<M, T>) -> Self
    where
        Column<M, T>: Copy + Send + Sync + 'static,
    {
        let mut field = Self::bind(label, "datetime", column);
        field.hide_form = true;
        field.read = Arc::new(move |model: &M| {
            column.get(model).moment().map_or(Value::Null, |timestamp| {
                json!(timestamp.format("%Y-%m-%dT%H:%M:%SZ"))
            })
        });

        field
    }

    pub fn badge(label: &'static str, column: Column<M, String>) -> Self {
        let mut field = Self::bind(label, "badge", column);
        field.hide_form = true;

        field
    }

    pub fn url<T: TextValue>(label: &'static str, column: Column<M, T>) -> Self
    where
        Column<M, T>: Copy + Send + Sync + 'static,
    {
        Self::bind(label, "url", column)
    }

    #[cfg(feature = "spatie-translatable")]
    pub(crate) fn translatable_column(
        label: &'static str,
        component: &'static str,
        column: Column<M, laravel::db::Json<Value>>,
        translate: Translate,
    ) -> Self
    where
        Column<M, laravel::db::Json<Value>>: Copy + Send + Sync + 'static,
    {
        let mut field = Self::bind(label, component, column);
        field.hide_index = component == "markdown";
        field.translate = Some(translate);

        field
    }

    pub fn rule(
        mut self,
        check: impl Fn(&Value) -> Option<String> + Send + Sync + 'static,
    ) -> Self {
        self.rules.push(Arc::new(check));

        self
    }

    pub(crate) fn rule_message(&self, value: &Value) -> Option<String> {
        self.rules.iter().find_map(|check| check(value))
    }

    pub fn locales<const N: usize>(mut self, locales: [&'static str; N]) -> Self {
        self.locales = locales.to_vec();

        self
    }

    pub(crate) fn translator(&self) -> Option<&Translate> {
        self.translate.as_ref()
    }

    pub(crate) fn locale_list(&self) -> &[&'static str] {
        &self.locales
    }

    pub(crate) fn translations(&self, stored: &Value) -> Value {
        let mut translations = Map::new();
        for locale in &self.locales {
            let text = stored
                .get(*locale)
                .and_then(Value::as_str)
                .unwrap_or_default();
            translations.insert((*locale).to_owned(), json!(text));
        }

        Value::Object(translations)
    }

    pub(crate) fn checked_translations(&self, value: &Value) -> Result<Value, String> {
        let not_translations = || {
            self.message(
                "translations",
                "The :attribute field must be a set of translations.",
                &[],
            )
        };
        let posted = match value {
            Value::Null => &Map::new(),
            Value::Object(posted) => posted,
            _ => return Err(not_translations()),
        };
        let mut translations = Map::new();
        for (locale, item) in posted {
            if !self.locales.contains(&locale.as_str()) {
                return Err(self.message(
                    "translation_locale",
                    "The :attribute field has no :locale translation.",
                    &[(":locale", locale.clone())],
                ));
            }
            let text = match item {
                Value::Null => continue,
                Value::String(text) => text,
                _ => return Err(not_translations()),
            };
            if text.is_empty() {
                continue;
            }
            let label = format!("{} ({})", self.label, locale.to_uppercase());
            if let Some(message) = self.length_message(&label, text) {
                return Err(message);
            }
            translations.insert(locale.clone(), json!(text));
        }
        let default_missing = self
            .locales
            .first()
            .is_some_and(|locale| !translations.contains_key(*locale));
        if self.required && default_missing {
            return Err(self.required_message());
        }

        Ok(Value::Object(translations))
    }

    pub fn link_text(mut self, text: &'static str) -> Self {
        self.link_text = Some(text);

        self
    }

    pub fn color(label: &'static str, column: Column<M, String>) -> Self {
        Self::bind(label, "color", column)
    }

    pub fn decimal(label: &'static str, column: Column<M, Decimal>) -> Self
    where
        Column<M, Decimal>: Copy + Send + Sync + 'static,
    {
        Self::bind(label, "decimal", column)
    }

    pub fn map<const N: usize>(mut self, variants: [(&'static str, &'static str); N]) -> Self {
        self.variants = variants.to_vec();

        self
    }

    pub fn places(mut self, places: u32) -> Self {
        self.places = Some(places);

        self
    }

    pub fn min_decimal(mut self, min: &'static str) -> Self {
        self.min_decimal = Some(
            min.parse()
                .expect("min_decimal takes a decimal such as \"0\""),
        );

        self
    }

    pub fn max_decimal(mut self, max: &'static str) -> Self {
        self.max_decimal = Some(
            max.parse()
                .expect("max_decimal takes a decimal such as \"5\""),
        );

        self
    }

    fn bind<T>(label: &'static str, component: &'static str, column: Column<M, T>) -> Self
    where
        T: Serialize + DeserializeOwned + IntoExpr + Send + Sync + 'static,
        Column<M, T>: Copy + Send + Sync + 'static,
    {
        let mut field = Self::named::<T>(label, component, column.name());
        field.read = Arc::new(move |model: &M| {
            serde_json::to_value(column.get(model)).unwrap_or(Value::Null)
        });

        field
    }

    pub fn checklist<Options, Listed, Load, Loaded, Save, Saved>(
        label: &'static str,
        name: &'static str,
        options: Options,
        load: Load,
        save: Save,
    ) -> Self
    where
        Options: Fn(U) -> Listed + Send + Sync + 'static,
        Listed: Future<Output = laravel::Result<Vec<SelectOption>>> + Send + 'static,
        Load: Fn(U, M) -> Loaded + Send + Sync + 'static,
        Loaded: Future<Output = laravel::Result<Vec<Value>>> + Send + 'static,
        Save: Fn(U, M, Vec<Value>) -> Saved + Send + Sync + 'static,
        Saved: Future<Output = laravel::Result<()>> + Send + 'static,
    {
        let mut field = Self::named::<String>(label, "checklist", name);
        field.hide_index = true;
        field.checklist = Some(Checklist {
            options: Arc::new(move |user| Box::pin(options(user))),
            load: Arc::new(move |user, record| Box::pin(load(user, record))),
            save: Arc::new(move |user, record, values| Box::pin(save(user, record, values))),
        });

        field
    }

    pub fn markdown<T: TextValue>(label: &'static str, column: Column<M, T>) -> Self
    where
        Column<M, T>: Copy + Send + Sync + 'static,
    {
        let mut field = Self::bind(label, "markdown", column);
        field.hide_index = true;

        field
    }

    pub fn tags<Suggest, Suggested, Load, Loaded, Save, Saved>(
        label: &'static str,
        name: &'static str,
        suggest: Suggest,
        load: Load,
        save: Save,
    ) -> Self
    where
        Suggest: Fn(U) -> Suggested + Send + Sync + 'static,
        Suggested: Future<Output = laravel::Result<Vec<String>>> + Send + 'static,
        Load: Fn(U, M) -> Loaded + Send + Sync + 'static,
        Loaded: Future<Output = laravel::Result<Vec<String>>> + Send + 'static,
        Save: Fn(U, M, Vec<String>) -> Saved + Send + Sync + 'static,
        Saved: Future<Output = laravel::Result<()>> + Send + 'static,
    {
        let mut field = Self::named::<String>(label, "tags", name);
        field.hide_index = true;
        field.checklist = Some(Checklist {
            options: Arc::new(move |user| {
                let suggested = suggest(user);
                Box::pin(async move {
                    let names = suggested.await?;

                    Ok(names
                        .into_iter()
                        .map(|name| SelectOption::new(Value::String(name.clone()), name))
                        .collect())
                })
            }),
            load: Arc::new(move |user, record| {
                let loaded = load(user, record);
                Box::pin(async move {
                    let names = loaded.await?;

                    Ok(names.into_iter().map(Value::String).collect())
                })
            }),
            save: Arc::new(move |user, record, values: Vec<Value>| {
                let names = values
                    .into_iter()
                    .filter_map(|value| value.as_str().map(str::to_owned))
                    .collect();
                Box::pin(save(user, record, names))
            }),
        });

        field
    }

    pub(crate) fn media(
        label: &'static str,
        component: &'static str,
        name: &'static str,
        parts: crate::media::MediaParts<M, U>,
        hide_index: bool,
    ) -> Self {
        let mut field = Self::named::<String>(label, component, name);
        field.hide_index = hide_index;
        field.media = Some(parts);

        field
    }

    pub(crate) fn media_parts(&self) -> Option<&crate::media::MediaParts<M, U>> {
        self.media.as_ref()
    }

    pub(crate) fn media_parts_mut(&mut self) -> Option<&mut crate::media::MediaParts<M, U>> {
        self.media.as_mut()
    }

    pub(crate) fn is_tags(&self) -> bool {
        self.component == "tags"
    }

    pub(crate) fn is_markdown(&self) -> bool {
        self.component == "markdown"
    }

    pub(crate) fn checked_tags(&self, value: &Value) -> Result<Vec<Value>, String> {
        let Some(posted) = value.as_array() else {
            return Err(self.type_message());
        };
        let mut names: Vec<Value> = Vec::with_capacity(posted.len());
        for item in posted.iter().filter(|item| !item.is_null()) {
            let Some(text) = item.as_str() else {
                return Err(self.type_message());
            };
            let name = text.trim();
            if name.is_empty() || names.iter().any(|known| known == name) {
                continue;
            }
            if name.chars().count() > MAX_TAG_LENGTH {
                return Err(self.message(
                    "tag_max",
                    "Each tag may not be longer than 50 characters.",
                    &[],
                ));
            }
            names.push(Value::String(name.to_owned()));
        }
        if names.len() > MAX_TAGS {
            return Err(self.message("tags_max", "There may not be more than 20 tags.", &[]));
        }

        Ok(names)
    }

    pub fn computed(mut self, read: impl Fn(&M) -> Value + Send + Sync + 'static) -> Self {
        self.read = Arc::new(read);
        self.computed = true;
        self.hide_form = true;

        self
    }

    pub fn computed_with<Resolver, Resolved>(mut self, resolve: Resolver) -> Self
    where
        Resolver: Fn(U, M) -> Resolved + Send + Sync + 'static,
        Resolved: Future<Output = laravel::Result<Value>> + Send + 'static,
    {
        self.read = Arc::new(|_: &M| Value::Null);
        self.resolve = Some(Arc::new(move |user, record| {
            Box::pin(resolve(user, record))
        }));
        self.computed = true;
        self.hide_form = true;

        self
    }

    pub(crate) fn resolver(&self) -> Option<&Resolve<M, U>> {
        self.resolve.as_ref()
    }

    pub fn url_input(label: &'static str, name: &'static str) -> Self {
        Self::named::<String>(label, "url", name)
    }

    pub fn badge_input(label: &'static str, name: &'static str) -> Self {
        Self::named::<String>(label, "badge", name)
    }

    pub fn text_input(label: &'static str, name: &'static str) -> Self {
        Self::named::<String>(label, "text", name)
    }

    pub fn number_input(label: &'static str, name: &'static str) -> Self {
        Self::named::<i64>(label, "number", name)
    }

    pub fn date_input(label: &'static str, name: &'static str) -> Self {
        Self::named::<Date>(label, "date", name)
    }

    pub fn select_input(label: &'static str, name: &'static str, lookup: Lookup<U>) -> Self {
        let mut field = Self::named::<String>(label, "select", name);
        field.lookup = Some(lookup);

        field
    }

    fn named<T>(label: &'static str, component: &'static str, attribute: &'static str) -> Self
    where
        T: Serialize + DeserializeOwned + IntoExpr + Send + Sync + 'static,
    {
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
            unsortable: false,
            hide_index: false,
            hide_detail: false,
            hide_form: false,
            lookup: None,
            variants: Vec::new(),
            places: None,
            min_decimal: None,
            max_decimal: None,
            relation: None,
            children: None,
            morph: None,
            read: Arc::new(|_: &M| Value::Null),
            write: Arc::new(move |values: Values, value: Value| {
                let typed: T = serde_json::from_value(value).map_err(|_| WrongType)?;

                Ok(values.set(attribute, typed))
            }),
            messages: Vec::new(),
            checklist: None,
            media: None,
            computed: false,
            resolve: None,
            link_text: None,
            locales: Vec::new(),
            translate: None,
            rules: Vec::new(),
            parent: false,
            collapsed: false,
            tab: None,
            filterable: false,
            equals: Arc::new(move |value: Value| {
                let typed: T = serde_json::from_value(value).ok()?;

                Some(qualified::<M>(attribute).eq(typed))
            }),
        }
    }

    pub fn required(mut self) -> Self {
        self.required = true;

        self
    }

    pub fn parent(mut self) -> Self {
        assert!(
            self.component == "belongs_to",
            "panel: parent() needs a BelongsTo field, and {:?} is {}",
            self.attribute,
            self.component
        );
        self.parent = true;

        self
    }

    pub fn collapsed(mut self) -> Self {
        self.require_relation_card("collapsed()");
        self.collapsed = true;

        self
    }

    pub fn tab(mut self, name: &'static str) -> Self {
        self.require_relation_card("tab()");
        self.tab = Some(name);

        self
    }

    fn require_relation_card(&self, builder: &str) {
        assert!(
            self.is_relation_card(),
            "panel: {builder} needs a HasMany or MorphMany field, and {:?} is {}",
            self.attribute,
            self.component
        );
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

    pub fn sortable(mut self, on: bool) -> Self {
        self.unsortable = !on;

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

    pub fn filterable(mut self) -> Self {
        self.filterable = true;

        self
    }

    pub(crate) fn is_filterable(&self) -> bool {
        self.filterable
    }

    pub(crate) fn filter_kind(&self) -> Option<&'static str> {
        match self.component {
            "select" | "badge" | "belongs_to" => Some("select"),
            "date" | "datetime" => Some("date_range"),
            _ => None,
        }
    }

    pub(crate) fn filter(&self) -> Option<Filter<M, U>>
    where
        U: 'static,
    {
        if !self.filterable {
            return None;
        }
        let kind = self.filter_kind()?;
        let attribute = self.attribute;
        if kind == "date_range" {
            return Some(Filter {
                key: attribute,
                label: self.label,
                kind,
                options: None,
                apply: Arc::new(move |_user, mut query, input| {
                    if let Some(from) = input.from {
                        query = query.filter(qualified::<M>(attribute).date().ge(from.to_string()));
                    }
                    if let Some(to) = input.to {
                        query = query.filter(qualified::<M>(attribute).date().le(to.to_string()));
                    }

                    query
                }),
            });
        }
        let options: OptionsLookup<U> = if let Some(relation) = &self.relation {
            relation.options.clone()
        } else if let Some(lookup) = self.lookup {
            Arc::new(move |user| lookup(user))
        } else {
            let fixed = variant_options(&self.variants);
            Arc::new(move |_user| {
                let fixed = fixed.clone();

                Box::pin(async move { Ok(fixed) })
            })
        };
        let equals = self.equals.clone();

        Some(Filter {
            key: attribute,
            label: self.label,
            kind,
            options: Some(options),
            apply: Arc::new(move |_user, query, input| {
                match input.selected.clone().and_then(|value| equals(value)) {
                    Some(condition) => query.filter(condition),
                    None => query,
                }
            }),
        })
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

    pub(crate) fn component(&self) -> &'static str {
        self.component
    }

    pub(crate) fn bounds(&self) -> (Option<i64>, Option<i64>) {
        (self.min, self.max)
    }

    pub(crate) fn related_key(&self) -> Option<&'static str> {
        self.relation.as_ref().map(|relation| relation.key)
    }

    pub(crate) fn has_lookup(&self) -> bool {
        self.lookup.is_some()
    }

    pub(crate) async fn choices(&self, user: &U) -> laravel::Result<Vec<SelectOption>> {
        if let Some(lookup) = self.lookup {
            return lookup(user).await;
        }

        Ok(variant_options(&self.variants))
    }

    pub(crate) fn condition_for(&self, value: Value) -> Option<Condition> {
        (self.equals)(value)
    }

    pub fn messages<const N: usize>(mut self, messages: [(&'static str, &'static str); N]) -> Self {
        self.messages.extend(messages);

        self
    }

    pub(crate) fn message(
        &self,
        rule: &str,
        fallback: &str,
        replacements: &[(&str, String)],
    ) -> String {
        self.message_for(self.label, rule, fallback, replacements)
    }

    fn message_for(
        &self,
        label: &str,
        rule: &str,
        fallback: &str,
        replacements: &[(&str, String)],
    ) -> String {
        let template = self
            .messages
            .iter()
            .find(|(key, _)| *key == rule)
            .map_or(fallback, |(_, text)| text);
        let mut message = template.replace(":attribute", &label.to_lowercase());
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

    fn length_message(&self, label: &str, text: &str) -> Option<String> {
        let length = text.chars().count() as i64;

        self.max.filter(|max| length > *max).map(|max| {
            self.message_for(
                label,
                "max",
                "The :attribute field must not be longer than :max characters.",
                &[(":max", max.to_string())],
            )
        })
    }

    pub fn bounds_message(&self, value: &Value) -> Option<String> {
        if self.component == "text" || self.component == "markdown" {
            return self.length_message(self.label, value.as_str()?);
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

    pub fn normalize(&self, value: &Value) -> Result<Value, String> {
        match self.component {
            "color" => self.normalize_color(value),
            "url" => self.normalize_url(value),
            "decimal" => self.normalize_decimal(value),
            _ => Ok(value.clone()),
        }
    }

    fn normalize_color(&self, value: &Value) -> Result<Value, String> {
        let text = value.as_str().unwrap_or_default();
        let hex = text.strip_prefix('#').unwrap_or_default();
        if hex.len() != 6 || !hex.chars().all(|digit| digit.is_ascii_hexdigit()) {
            return Err(self.color_message());
        }

        Ok(json!(text.to_lowercase()))
    }

    fn normalize_url(&self, value: &Value) -> Result<Value, String> {
        let text = value.as_str().unwrap_or_default();
        let Ok(parsed) = url::Url::parse(text) else {
            return Err(self.message("url", "The :attribute field must be a valid URL.", &[]));
        };
        let web = matches!(parsed.scheme(), "http" | "https");
        if !web || parsed.host_str().is_none_or(str::is_empty) {
            return Err(self.message("url", "The :attribute field must be a valid URL.", &[]));
        }

        Ok(value.clone())
    }

    fn normalize_decimal(&self, value: &Value) -> Result<Value, String> {
        let number: Decimal = match value {
            Value::String(text) => text.parse().map_err(|_| self.type_message())?,
            Value::Number(number) => number
                .to_string()
                .parse()
                .map_err(|_| self.type_message())?,
            _ => return Err(self.type_message()),
        };
        if let Some(places) = self
            .places
            .filter(|places| number.fractional_digit_count() > i64::from(*places))
        {
            return Err(self.places_message(places));
        }
        if let Some(min) = self.min_decimal.as_ref().filter(|min| number < **min) {
            return Err(self.message(
                "min",
                "The :attribute field must be at least :min.",
                &[(":min", min.to_string())],
            ));
        }
        if let Some(max) = self.max_decimal.as_ref().filter(|max| number > **max) {
            return Err(self.message(
                "max",
                "The :attribute field must not be greater than :max.",
                &[(":max", max.to_string())],
            ));
        }

        Ok(json!(number.to_string()))
    }

    pub fn color_message(&self) -> String {
        self.message(
            "color",
            "The :attribute field must be a hex color like #1e3a8a.",
            &[],
        )
    }

    pub fn places_message(&self, places: u32) -> String {
        self.message(
            "places",
            "The :attribute field may have at most :places decimal places.",
            &[(":places", places.to_string())],
        )
    }

    pub async fn allows_option(&self, user: &U, value: &Value) -> laravel::Result<bool> {
        if let Some(relation) = &self.relation {
            let Some(id) = value.as_u64() else {
                return Ok(false);
            };

            return (relation.in_scope)(user, id).await;
        }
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

    pub(crate) fn relation(&self) -> Option<&Relation<U>> {
        self.relation.as_ref()
    }

    pub(crate) fn children(&self) -> Option<&Children<U>> {
        self.children.as_ref()
    }

    pub(crate) fn is_relation_card(&self) -> bool {
        matches!(self.component, "has_many" | "morph_many")
    }

    pub(crate) fn is_parent(&self) -> bool {
        self.parent
    }

    pub(crate) fn is_collapsed(&self) -> bool {
        self.collapsed
    }

    pub(crate) fn tab_name(&self) -> Option<&'static str> {
        self.tab
    }

    pub(crate) fn morph(&self) -> Option<&MorphColumns<M, U>> {
        self.morph.as_ref()
    }

    pub(crate) fn is_column(&self) -> bool {
        self.children.is_none()
            && self.morph.is_none()
            && self.checklist.is_none()
            && self.media.is_none()
            && !self.computed
    }

    pub(crate) fn is_sortable(&self) -> bool {
        self.is_column() && self.translate.is_none() && !self.unsortable
    }

    pub(crate) fn is_computed(&self) -> bool {
        self.computed
    }

    pub(crate) fn checklist_parts(&self) -> Option<&Checklist<M, U>> {
        self.checklist.as_ref()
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
            "sortable": self.is_sortable(),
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
        if self.component == "url" {
            object.insert("link_text".into(), json!(self.link_text));
        }
        if self.translate.is_some() {
            object.insert("locales".into(), json!(self.locales));
        }
        if let Some(suffix) = self.suffix {
            object.insert("suffix".into(), json!(suffix));
        }
        if self.grouped {
            object.insert("grouped".into(), json!(true));
        }
        if let Some(relation) = &self.relation {
            object.insert("resource".into(), json!(relation.key));
        }
        if let Some(children) = &self.children {
            object.insert("resource".into(), json!(children.key));
        }
        if self.parent {
            object.insert("parent".into(), json!(true));
        }
        if self.is_relation_card() {
            object.insert("collapsed".into(), json!(self.collapsed));
            object.insert("tab".into(), json!(self.tab));
        }
        if let Some(morph) = &self.morph {
            let types: Vec<Value> = morph
                .targets
                .iter()
                .map(|target| json!({ "value": target.value, "resource": target.relation.key, "label": target.label }))
                .collect();
            object.insert("types".into(), Value::Array(types));
        }
        if !self.variants.is_empty() {
            let variants: serde_json::Map<String, Value> = self
                .variants
                .iter()
                .map(|(value, variant)| ((*value).to_owned(), json!(variant)))
                .collect();
            object.insert("map".into(), Value::Object(variants));
        }
        if let Some(places) = self.places {
            object.insert("places".into(), json!(places));
        }
        if self.is_markdown() {
            object.insert("rendered".into(), json!(false));
        }
        crate::media::describe(self, object);
        if let Some(min) = &self.min_decimal {
            object.insert("min".into(), json!(min.to_string()));
        }
        if let Some(max) = &self.max_decimal {
            object.insert("max".into(), json!(max.to_string()));
        }
        if let Some(lookup) = self.lookup {
            let options = lookup(user).await?;
            let options: Vec<Value> = options.iter().map(SelectOption::describe).collect();
            object.insert("options".into(), Value::Array(options));
        }

        Ok(descriptor)
    }
}

fn expected_kind(component: &str) -> &'static str {
    match component {
        "number" => "whole number",
        "date" => "date",
        "decimal" => "decimal number",
        "checklist" | "tags" => "list",
        _ => "text value",
    }
}

pub trait ForeignKey: Serialize + DeserializeOwned + IntoExpr + Send + Sync + 'static {}

impl ForeignKey for u64 {}

impl ForeignKey for Option<u64> {}

impl<M: Model, U: laravel::auth::Authenticatable> Field<M, U> {
    pub fn belongs_to<R: Resource<User = U>>(
        label: &'static str,
        column: Column<M, impl ForeignKey>,
    ) -> Self
    where
        u64: ComparableTo<<R::Model as Model>::Key>,
    {
        let mut field = Self::bind(label, "belongs_to", column);
        field.relation = Some(Relation::to::<R>());

        field
    }

    pub fn has_many<R: Resource<User = U>>(
        label: &'static str,
        back: Column<R::Model, impl ForeignKey>,
    ) -> Self
    where
        u64: ComparableTo<<R::Model as Model>::Key>,
    {
        Self::listing(label, "has_many", R::KEY, Children::of::<R, _>(back))
    }

    pub fn morph_many<R: Resource<User = U>>(label: &'static str, name: &'static str) -> Self {
        Self::listing(label, "morph_many", R::KEY, Children::morph::<R>(name))
    }

    pub fn morph_to<T>(
        label: &'static str,
        type_column: Column<M, T>,
        id_column: Column<M, u64>,
    ) -> Self
    where
        T: Serialize + DeserializeOwned + IntoExpr + Send + Sync + 'static,
        Column<M, T>: Copy + Send + Sync + 'static,
        Column<M, u64>: Copy + Send + Sync + 'static,
    {
        let type_name = type_column.name();
        let mut field = Self::bind(label, "morph_to", id_column);
        field.attribute = type_name.strip_suffix("_type").unwrap_or(type_name);
        field.hide_form = true;
        field.morph = Some(MorphColumns {
            type_column: type_name,
            id_column: id_column.name(),
            targets: Vec::new(),
            type_of: Arc::new(move |model: &M| {
                serde_json::to_value(type_column.get(model))
                    .ok()
                    .and_then(|value| value.as_str().map(str::to_owned))
                    .unwrap_or_default()
            }),
            id_of: Arc::new(move |model: &M| *id_column.get(model)),
        });

        field
    }

    #[cfg(feature = "spatie-activitylog")]
    pub(crate) fn morph_target(mut self, target: crate::relations::MorphTarget<U>) -> Self {
        if let Some(morph) = &mut self.morph {
            morph.targets.push(target);
        }

        self
    }

    pub fn type_of<R: Resource<User = U>>(mut self, value: &'static str) -> Self
    where
        u64: ComparableTo<<R::Model as Model>::Key>,
    {
        if let Some(morph) = &mut self.morph {
            morph.targets.push(MorphTarget {
                value,
                label: R::NAME,
                relation: Relation::to::<R>(),
            });
        }

        self
    }

    fn listing(
        label: &'static str,
        component: &'static str,
        key: &'static str,
        children: Children<U>,
    ) -> Self {
        Self {
            attribute: key,
            label,
            component,
            required: false,
            min: None,
            max: None,
            suffix: None,
            grouped: false,
            unique: false,
            searchable: false,
            unsortable: false,
            hide_index: true,
            hide_detail: false,
            hide_form: true,
            lookup: None,
            variants: Vec::new(),
            places: None,
            min_decimal: None,
            max_decimal: None,
            relation: None,
            children: Some(children),
            morph: None,
            read: Arc::new(|_: &M| Value::Null),
            write: Arc::new(|_: Values, _: Value| Err(WrongType)),
            messages: Vec::new(),
            filterable: false,
            equals: Arc::new(|_: Value| None),
            checklist: None,
            media: None,
            computed: false,
            resolve: None,
            link_text: None,
            locales: Vec::new(),
            translate: None,
            rules: Vec::new(),
            parent: false,
            collapsed: false,
            tab: None,
        }
    }
}

#[derive(Clone, Copy)]
pub enum View {
    Index,
    Detail,
    Form,
}

/// The column on the model's own table, such as `"vehicles"."make"`, so a
/// scope that joins a table sharing the column name stays unambiguous.
pub(crate) fn qualified<M: Model>(column: &str) -> laravel::db::Expr {
    laravel::db::col(format!("{}.{column}", M::META.table))
}

/// Whether a search for `term` narrows the rows: it isn't empty and a field
/// is searchable.
pub(crate) fn searches<M: Model, U>(fields: &[Field<M, U>], term: &str) -> bool {
    !term.is_empty() && fields.iter().any(Field::is_searchable)
}

/// The rows whose searchable columns contain `term`, ignoring case, or `None`
/// when the search narrows nothing. Columns are quoted for the connection
/// `query` runs on, which a scope may have moved it to, and that connection is
/// resolved only when there is a column to quote.
pub(crate) fn searchable_condition<M: Model, U, Q>(
    fields: &[Field<M, U>],
    term: &str,
    query: &laravel::db::Builder<Q>,
) -> laravel::Result<Option<Condition>> {
    if !searches(fields, term) {
        return Ok(None);
    }
    let driver = query.driver()?;

    Ok(fields
        .iter()
        .filter(|field| field.is_searchable())
        .map(|field| {
            let column = format!("{}.{}", M::META.table, field.attribute);
            contains_ignoring_case(driver, &column, term)
        })
        .reduce(|previous, next| previous | next))
}

/// The escape is `!`, not a backslash: MySQL and MariaDB read the backslash in
/// `ESCAPE '\'` as escaping the closing quote, while every database accepts `ESCAPE '!'`.
const LIKE_ESCAPE: char = '!';

// `contains_ignoring_case` writes the escape into its SQL as the literal `'!'`:
// `db::raw!` binds every `{value}` it's given and takes no SQL spliced into a
// template, so the clause can't read the const. This fails the build if they part.
const _: () = assert!(
    LIKE_ESCAPE == '!',
    "update ESCAPE '!' in contains_ignoring_case"
);

fn escape_like(term: &str) -> String {
    let mut escaped = String::with_capacity(term.len());
    for character in term.chars() {
        if matches!(character, LIKE_ESCAPE | '%' | '_') {
            escaped.push(LIKE_ESCAPE);
        }
        escaped.push(character);
    }

    escaped
}

/// Quotes a column the way the query builder quotes it for `driver`.
fn quote(driver: Driver, column: &str) -> String {
    let mark = match driver {
        Driver::Postgres => '"',
        Driver::MySql | Driver::MariaDb => '`',
        // SQLite reads a double-quoted name it can't resolve as a string, so a
        // misspelled column would match nothing; a backticked one always fails.
        Driver::Sqlite => '`',
    };

    column
        .split('.')
        .map(|part| {
            let doubled = part.replace(mark, &format!("{mark}{mark}"));
            format!("{mark}{doubled}{mark}")
        })
        .collect::<Vec<_>>()
        .join(".")
}

fn contains_ignoring_case(driver: Driver, column: &str, term: &str) -> Condition {
    let lowered = format!("LOWER({})", quote(driver, column));
    let pattern = format!("%{}%", escape_like(term));

    laravel::db::raw!(AssertSqlSafe(lowered))
        .into_expr()
        .like(laravel::db::raw!("LOWER({pattern}) ESCAPE '!'"))
}

#[cfg(test)]
mod tests {
    use laravel::config::database::{ConnectionConfig, Database};
    use laravel::db::{AnyConnection, DatabaseManager, Driver, Value};
    use laravel::model::model;

    use super::{Field, contains_ignoring_case, escape_like, quote, searchable_condition};

    /// A table named with a reserved word, so only a quoted name reads.
    #[model(table = "order")]
    pub struct Order {
        pub id: u64,
        pub name: String,
        pub note: String,
    }

    fn connect(url: &str) -> AnyConnection {
        DatabaseManager::new(&Database::default(), "/tmp")
            .connect(ConnectionConfig::new(url))
            .expect("a connection handle, which opens nothing")
    }

    #[test]
    fn the_search_condition_escapes_with_a_bang() {
        assert_eq!(escape_like(r"50% of a_b! c\d"), r"50!% of a!_b!! c\d");

        let sql = connect("sqlite::memory:")
            .table("order")
            .filter(contains_ignoring_case(Driver::Sqlite, "order.name", "5_%"))
            .to_sql()
            .expect("the query compiles");

        assert_eq!(
            sql.text(),
            "select * from `order` where LOWER(`order`.`name`) like LOWER(?) ESCAPE '!'"
        );
        assert_eq!(sql.bindings(), [Value::Text(Some("%5!_!%%".into()))]);
    }

    #[test]
    fn search_columns_are_quoted_for_each_driver() {
        for (driver, want) in [
            (Driver::Postgres, r#""order"."na""me`""#),
            (Driver::MySql, "`order`.`na\"me```"),
            (Driver::MariaDb, "`order`.`na\"me```"),
            (Driver::Sqlite, "`order`.`na\"me```"),
        ] {
            assert_eq!(quote(driver, "order.na\"me`"), want, "{driver:?}");
        }
    }

    /// The query runs on its own connection, which a scope may have moved it
    /// to. No application runs here, so reading the model's default
    /// connection instead would panic.
    #[test]
    fn search_columns_are_quoted_for_the_querys_own_connection() {
        let fields: Vec<Field<Order, ()>> = vec![Field::text("Name", Order::name).searchable()];
        for (url, want) in [
            (
                "postgres://localhost/pulsar",
                r#"select * from "order" where (LOWER("order"."name"))::text ilike LOWER($1) ESCAPE '!'"#,
            ),
            (
                "sqlite::memory:",
                "select * from `order` where LOWER(`order`.`name`) like LOWER(?) ESCAPE '!'",
            ),
        ] {
            let query = connect(url).table("order");
            let condition = searchable_condition(&fields, "a", &query)
                .expect("the driver resolves")
                .expect("a searchable field");
            let sql = query
                .filter(condition)
                .to_sql()
                .expect("the query compiles");

            assert_eq!(sql.text(), want, "{url}");
        }
    }

    /// No application runs here, so resolving any connection would panic.
    #[test]
    fn a_search_with_nothing_to_search_never_resolves_a_connection() {
        let searchable: Vec<Field<Order, ()>> = vec![Field::text("Name", Order::name).searchable()];
        let unsearchable: Vec<Field<Order, ()>> = vec![Field::text("Note", Order::note)];

        let none =
            searchable_condition(&unsearchable, "a", &Order::query()).expect("nothing to resolve");
        assert!(none.is_none(), "no field is searchable");
        let empty =
            searchable_condition(&searchable, "", &Order::query()).expect("nothing to resolve");
        assert!(empty.is_none(), "an empty search matches every row");
    }
}
