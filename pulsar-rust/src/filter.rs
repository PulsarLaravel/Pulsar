use std::collections::HashMap;
use std::future::Future;
use std::sync::Arc;

use laravel::db::Builder;
use laravel::time::civil::Date;
use serde_json::{Value, json};

use crate::field::{Lookup, SelectOption};
use crate::relations::OptionsLookup;

type Apply<M, U> = Arc<dyn Fn(&U, Builder<M>, &FilterInput) -> Builder<M> + Send + Sync>;

#[derive(Default)]
pub(crate) struct FilterInput {
    pub selected: Option<Value>,
    pub from: Option<Date>,
    pub to: Option<Date>,
}

pub struct Filter<M, U> {
    pub(crate) key: &'static str,
    pub(crate) label: &'static str,
    pub(crate) kind: &'static str,
    pub(crate) options: Option<OptionsLookup<U>>,
    pub(crate) apply: Apply<M, U>,
}

impl<M: 'static, U: 'static> Filter<M, U> {
    pub fn select(
        key: &'static str,
        label: &'static str,
        options: Lookup<U>,
        apply: impl Fn(&U, Builder<M>, &str) -> Builder<M> + Send + Sync + 'static,
    ) -> Self {
        Self {
            key,
            label,
            kind: "select",
            options: Some(Arc::new(move |user| options(user))),
            apply: Arc::new(move |user, query, input| {
                let selected = input.selected.as_ref().map(value_text).unwrap_or_default();

                apply(user, query, &selected)
            }),
        }
    }

    pub fn select_from<Options, Listed>(
        key: &'static str,
        label: &'static str,
        options: Options,
        apply: impl Fn(&U, Builder<M>, &str) -> Builder<M> + Send + Sync + 'static,
    ) -> Self
    where
        Options: Fn() -> Listed + Send + Sync + 'static,
        Listed: Future<Output = laravel::Result<Vec<SelectOption>>> + Send + 'static,
    {
        Self {
            key,
            label,
            kind: "select",
            options: Some(Arc::new(move |_user| Box::pin(options()))),
            apply: Arc::new(move |user, query, input| {
                let selected = input.selected.as_ref().map(value_text).unwrap_or_default();

                apply(user, query, &selected)
            }),
        }
    }

    pub fn boolean(
        key: &'static str,
        label: &'static str,
        apply: impl Fn(&U, Builder<M>) -> Builder<M> + Send + Sync + 'static,
    ) -> Self {
        Self {
            key,
            label,
            kind: "boolean",
            options: None,
            apply: Arc::new(move |user, query, _input| apply(user, query)),
        }
    }

    pub fn date_range(
        key: &'static str,
        label: &'static str,
        apply: impl Fn(&U, Builder<M>, Option<Date>, Option<Date>) -> Builder<M> + Send + Sync + 'static,
    ) -> Self {
        Self {
            key,
            label,
            kind: "date_range",
            options: None,
            apply: Arc::new(move |user, query, input| apply(user, query, input.from, input.to)),
        }
    }
}

impl<M, U> Filter<M, U> {
    pub(crate) fn read(
        &self,
        params: &HashMap<String, String>,
        options: &[SelectOption],
    ) -> (FilterInput, Value) {
        let name = format!("filter_{}", self.key);
        match self.kind {
            "boolean" => {
                if params.get(&name).map(String::as_str) != Some("1") {
                    return (FilterInput::default(), Value::Null);
                }

                (FilterInput::default(), Value::Bool(true))
            }
            "date_range" => {
                let from = params
                    .get(&format!("{name}_from"))
                    .and_then(|text| parse_date(text));
                let to = params
                    .get(&format!("{name}_to"))
                    .and_then(|text| parse_date(text));
                if from.is_none() && to.is_none() {
                    return (FilterInput::default(), Value::Null);
                }
                let value = json!({
                    "from": from.map(|date| date.to_string()),
                    "to": to.map(|date| date.to_string()),
                });

                (
                    FilterInput {
                        selected: None,
                        from,
                        to,
                    },
                    value,
                )
            }
            _ => {
                let Some(raw) = params.get(&name).filter(|raw| !raw.is_empty()) else {
                    return (FilterInput::default(), Value::Null);
                };
                let Some(option) = options
                    .iter()
                    .find(|option| value_text(&option.value) == *raw)
                else {
                    return (FilterInput::default(), Value::Null);
                };
                let input = FilterInput {
                    selected: Some(option.value.clone()),
                    from: None,
                    to: None,
                };

                (input, option.value.clone())
            }
        }
    }
}

pub(crate) fn valid_filter_key(key: &str) -> bool {
    let mut characters = key.chars();
    let starts_well = characters
        .next()
        .is_some_and(|first| first.is_ascii_lowercase());

    starts_well
        && characters.all(|character| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || character == '_'
        })
}

fn value_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

fn parse_date(text: &str) -> Option<Date> {
    let date: Date = text.parse().ok()?;
    if date.to_string() != text {
        return None;
    }

    Some(date)
}

pub(crate) fn variant_options(variants: &[(&'static str, &'static str)]) -> Vec<SelectOption> {
    let mut keys: Vec<&str> = variants.iter().map(|(key, _)| *key).collect();
    keys.sort_unstable();

    keys.into_iter()
        .map(|key| SelectOption::new(Value::String(key.to_owned()), capitalize(key)))
        .collect()
}

fn capitalize(text: &str) -> String {
    let mut characters = text.chars();
    let Some(first) = characters.next() else {
        return String::new();
    };

    first.to_uppercase().chain(characters).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_must_be_written_as_year_month_day() {
        assert_eq!(
            parse_date("2026-12-01").map(|date| date.to_string()),
            Some("2026-12-01".to_owned())
        );
        assert!(parse_date("12/01/2026").is_none());
        assert!(parse_date("2026-13-40").is_none());
        assert!(parse_date("2026-12-01T00:00").is_none());
    }

    #[test]
    fn badge_options_are_sorted_and_capitalized() {
        let options = variant_options(&[("out", "info"), ("available", "success")]);
        let labels: Vec<&str> = options.iter().map(|option| option.label.as_str()).collect();

        assert_eq!(labels, ["Available", "Out"]);
    }
}
