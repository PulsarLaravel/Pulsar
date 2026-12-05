use std::future::Future;
use std::sync::Arc;

use laravel::time::civil::Date;
use serde_json::{Map, Value};

use crate::field::Field;
use crate::resource::BoxFuture;

type ActionRun<M, U> =
    Arc<dyn Fn(U, M, ActionInput) -> BoxFuture<'static, laravel::Result<()>> + Send + Sync>;

type ActionCheck<M, U> = Arc<dyn Fn(&U, &M) -> bool + Send + Sync>;

pub const MAX_ACTION_RECORDS: usize = 100;

const SHOWN_FAILURES: usize = 3;

pub struct Action<M, U> {
    pub(crate) key: &'static str,
    pub(crate) label: &'static str,
    pub(crate) fields: Vec<Field<M, U>>,
    pub(crate) bulk: bool,
    pub(crate) destructive: bool,
    pub(crate) confirm: Option<&'static str>,
    pub(crate) can: Option<ActionCheck<M, U>>,
    pub(crate) run: ActionRun<M, U>,
}

impl<M, U> Action<M, U> {
    pub fn new<Run, Done>(key: &'static str, label: &'static str, run: Run) -> Self
    where
        Run: Fn(U, M, ActionInput) -> Done + Send + Sync + 'static,
        Done: Future<Output = laravel::Result<()>> + Send + 'static,
    {
        Self {
            key,
            label,
            fields: Vec::new(),
            bulk: false,
            destructive: false,
            confirm: None,
            can: None,
            run: Arc::new(move |user, record, input| Box::pin(run(user, record, input))),
        }
    }

    pub fn fields(mut self, fields: Vec<Field<M, U>>) -> Self {
        self.fields = fields;

        self
    }

    pub fn bulk(mut self) -> Self {
        self.bulk = true;

        self
    }

    pub fn destructive(mut self) -> Self {
        self.destructive = true;

        self
    }

    pub fn confirm(mut self, text: &'static str) -> Self {
        self.confirm = Some(text);

        self
    }

    pub fn can(mut self, check: impl Fn(&U, &M) -> bool + Send + Sync + 'static) -> Self {
        self.can = Some(Arc::new(check));

        self
    }

    pub(crate) fn allows(&self, user: &U, record: &M) -> bool {
        self.can.as_ref().is_none_or(|check| check(user, record))
    }
}

#[derive(Clone, Debug, Default)]
pub struct ActionInput {
    values: Map<String, Value>,
    pub(crate) media: Vec<(&'static str, Vec<Value>)>,
}

impl ActionInput {
    pub(crate) fn new(values: Map<String, Value>, media: Vec<(&'static str, Vec<Value>)>) -> Self {
        Self { values, media }
    }

    pub fn value(&self, name: &str) -> Option<&Value> {
        self.values.get(name)
    }

    pub fn int(&self, name: &str) -> i64 {
        self.values
            .get(name)
            .and_then(Value::as_i64)
            .unwrap_or_default()
    }

    pub fn text(&self, name: &str) -> &str {
        self.values
            .get(name)
            .and_then(Value::as_str)
            .unwrap_or_default()
    }

    pub fn date(&self, name: &str) -> Option<Date> {
        self.values.get(name).and_then(Value::as_str)?.parse().ok()
    }
}

pub(crate) struct Failure {
    pub id: u64,
    pub reason: String,
}

pub(crate) fn summary(label: &str, singular: &str, total: usize, failures: &[Failure]) -> String {
    if failures.is_empty() && total == 1 {
        return format!("{label}: done.");
    }
    if failures.is_empty() {
        return format!("{label}: {total} done.");
    }

    let mut summary = format!("{label}: {} of {total} done.", total - failures.len());
    for failure in failures.iter().take(SHOWN_FAILURES) {
        summary.push_str(&format!(" {singular} #{}: {}.", failure.id, failure.reason));
    }
    if failures.len() > SHOWN_FAILURES {
        summary.push_str(&format!(" And {} more.", failures.len() - SHOWN_FAILURES));
    }

    summary
}

#[cfg(test)]
mod tests {
    use super::{Failure, summary};

    fn failure(id: u64, reason: &str) -> Failure {
        Failure {
            id,
            reason: reason.to_owned(),
        }
    }

    #[test]
    fn summary_for_one_record() {
        assert_eq!(
            summary("Check out", "Reservation", 1, &[]),
            "Check out: done."
        );
    }

    #[test]
    fn summary_for_many_records() {
        assert_eq!(summary("Cancel", "Reservation", 3, &[]), "Cancel: 3 done.");
    }

    #[test]
    fn summary_names_failures() {
        assert_eq!(
            summary("Cancel", "Reservation", 3, &[failure(9, "not allowed")]),
            "Cancel: 2 of 3 done. Reservation #9: not allowed."
        );
    }

    #[test]
    fn summary_names_three_failures_then_counts() {
        let failures = [
            failure(1, "not found"),
            failure(2, "not allowed"),
            failure(3, "A completed reservation can't make that change"),
            failure(4, "not found"),
            failure(5, "not found"),
        ];

        assert_eq!(
            summary("Cancel", "Reservation", 6, &failures),
            "Cancel: 1 of 6 done. Reservation #1: not found. Reservation #2: not allowed. Reservation #3: A completed reservation can't make that change. And 2 more."
        );
    }
}
