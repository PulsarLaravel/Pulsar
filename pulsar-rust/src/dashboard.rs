use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::sync::Arc;

use laravel::auth::{Auth, Authenticatable};
use laravel::container::Inject;
use laravel::db::Builder;
use laravel::inertia::{self, Page};
use laravel::model::Column;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::time::tz::TimeZone;
use laravel::time::{Timestamp, ToSpan};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::field::qualified;
use crate::live::{self, Live};
use crate::pages::{query_params, signed_in};

use crate::resource::{BoxFuture, Resource, valid_key};

pub const MAX_RANGE_DAYS: u32 = 365;

type Compute<U> = Arc<
    dyn Fn(U, Option<u32>) -> BoxFuture<'static, laravel::Result<Option<Map<String, Value>>>>
        + Send
        + Sync,
>;

type Check = Arc<dyn Fn() -> Option<String> + Send + Sync>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Period {
    pub start: Timestamp,
    pub end: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bar {
    pub label: String,
    pub value: u64,
    pub target: u64,
}

impl Bar {
    pub fn new(label: impl Into<String>, value: u64, target: u64) -> Self {
        Self {
            label: label.into(),
            value,
            target,
        }
    }
}

pub trait Day: Send + Sync + 'static {
    fn day(&self) -> Option<Date>;
}

impl Day for Timestamp {
    fn day(&self) -> Option<Date> {
        Some(self.to_zoned_datetime(TimeZone::UTC).date())
    }
}

impl Day for Date {
    fn day(&self) -> Option<Date> {
        Some(*self)
    }
}

impl<T: Day> Day for Option<T> {
    fn day(&self) -> Option<Date> {
        self.as_ref()?.day()
    }
}

pub struct Metric<U> {
    key: &'static str,
    label: &'static str,
    kind: &'static str,
    ranges: Vec<u32>,
    needs_ranges: bool,
    check: Option<Check>,
    compute: Compute<U>,
}

impl<U> Clone for Metric<U> {
    fn clone(&self) -> Self {
        Self {
            key: self.key,
            label: self.label,
            kind: self.kind,
            ranges: self.ranges.clone(),
            needs_ranges: self.needs_ranges,
            check: self.check.clone(),
            compute: self.compute.clone(),
        }
    }
}

impl<U: Clone + Send + Sync + 'static> Metric<U> {
    pub fn value<R, Compute, Done>(key: &'static str, label: &'static str, compute: Compute) -> Self
    where
        R: Resource<User = U>,
        Compute: Fn(U, Builder<R::Model>, Period) -> Done + Send + Sync + 'static,
        Done: Future<Output = laravel::Result<u64>> + Send + 'static,
    {
        let compute = Arc::new(compute);

        Self::build(key, label, "value", move |user: U, days: Option<u32>| {
            let compute = compute.clone();
            Box::pin(async move {
                if !R::view_any(&user).await?.allowed() {
                    return Ok(None);
                }
                let period = period_of(days.unwrap_or(1))?;
                let query = R::scope(&user, R::query()).await?;
                let value = compute(user.clone(), query, period).await?;

                let mut payload = Map::new();
                payload.insert("value".to_owned(), json!(value));
                payload.insert("previous".to_owned(), Value::Null);
                if days.is_some() {
                    let query = R::scope(&user, R::query()).await?;
                    let previous = compute(user, query, previous_period(period)).await?;
                    payload.insert("previous".to_owned(), json!(previous));
                }

                Ok(Some(payload))
            })
        })
    }

    pub fn trend<R, T>(key: &'static str, label: &'static str, column: Column<R::Model, T>) -> Self
    where
        R: Resource<User = U>,
        T: Day,
        Column<R::Model, T>: Copy + Send + Sync + 'static,
    {
        let mut metric = Self::build(key, label, "trend", move |user: U, days: Option<u32>| {
            Box::pin(async move {
                if !R::view_any(&user).await?.allowed() {
                    return Ok(None);
                }
                let days = days.unwrap_or(1);
                let period = period_of(days)?;
                let first = period.start.day().unwrap_or_default();
                let after = period.end.day().unwrap_or_default();
                let records = R::scope(&user, R::query())
                    .await?
                    .filter(
                        qualified::<R::Model>(column.name())
                            .date()
                            .ge(first.to_string()),
                    )
                    .filter(
                        qualified::<R::Model>(column.name())
                            .date()
                            .lt(after.to_string()),
                    )
                    .get()
                    .await?;

                let mut counts: HashMap<Date, u64> = HashMap::new();
                for record in &records {
                    if let Some(day) = column.get(record).day() {
                        *counts.entry(day).or_default() += 1;
                    }
                }
                let points: Vec<Value> = first
                    .series(1.day())
                    .take(days as usize)
                    .map(|day| json!({ "date": day.to_string(), "value": counts.get(&day).copied().unwrap_or_default() }))
                    .collect();
                let total: u64 = points
                    .iter()
                    .filter_map(|point| point["value"].as_u64())
                    .sum();

                let mut payload = Map::new();
                payload.insert("points".to_owned(), Value::Array(points));
                payload.insert("total".to_owned(), json!(total));

                Ok(Some(payload))
            })
        });
        metric.needs_ranges = true;

        metric
    }

    pub fn partition<R>(key: &'static str, label: &'static str, attribute: &'static str) -> Self
    where
        R: Resource<User = U>,
    {
        let mut metric = Self::build(
            key,
            label,
            "partition",
            move |user: U, _days: Option<u32>| {
                Box::pin(async move {
                    if !R::view_any(&user).await?.allowed() {
                        return Ok(None);
                    }
                    let fields = R::fields();
                    let Some(field) = fields.iter().find(|field| field.attribute == attribute)
                    else {
                        return Ok(None);
                    };
                    let query = R::scope(&user, R::query()).await?;

                    let mut slices = Vec::new();
                    for option in field.choices(&user).await? {
                        let Some(condition) = field.condition_for(option.value.clone()) else {
                            continue;
                        };
                        let count = query.clone().filter(condition).count().await?;
                        if count > 0 {
                            slices.push(json!({ "value": option.value, "label": option.label, "count": count }));
                        }
                    }

                    let mut payload = Map::new();
                    payload.insert("slices".to_owned(), Value::Array(slices));

                    Ok(Some(payload))
                })
            },
        );
        metric.check = Some(Arc::new(move || {
            let partitionable = R::fields().iter().any(|field| {
                field.attribute == attribute && matches!(field.component(), "select" | "badge")
            });
            if partitionable {
                return None;
            }

            Some(format!(
                "needs a Select or Badge field, and {attribute:?} isn't one"
            ))
        }));

        metric
    }

    pub fn progress<R, Compute, Done>(
        key: &'static str,
        label: &'static str,
        compute: Compute,
    ) -> Self
    where
        R: Resource<User = U>,
        Compute: Fn(U, Builder<R::Model>) -> Done + Send + Sync + 'static,
        Done: Future<Output = laravel::Result<Vec<Bar>>> + Send + 'static,
    {
        let compute = Arc::new(compute);

        Self::build(
            key,
            label,
            "progress",
            move |user: U, _days: Option<u32>| {
                let compute = compute.clone();
                Box::pin(async move {
                    if !R::view_any(&user).await?.allowed() {
                        return Ok(None);
                    }
                    let query = R::scope(&user, R::query()).await?;
                    let bars: Vec<Value> = compute(user, query)
                    .await?
                    .into_iter()
                    .map(|bar| json!({ "label": bar.label, "value": bar.value, "target": bar.target }))
                    .collect();

                    let mut payload = Map::new();
                    payload.insert("bars".to_owned(), Value::Array(bars));

                    Ok(Some(payload))
                })
            },
        )
    }

    pub fn ranges<const N: usize>(mut self, days: [u32; N]) -> Self {
        self.ranges = days.to_vec();

        self
    }

    fn build<Run>(key: &'static str, label: &'static str, kind: &'static str, compute: Run) -> Self
    where
        Run: Fn(U, Option<u32>) -> BoxFuture<'static, laravel::Result<Option<Map<String, Value>>>>
            + Send
            + Sync
            + 'static,
    {
        Self {
            key,
            label,
            kind,
            ranges: Vec::new(),
            needs_ranges: false,
            check: None,
            compute: Arc::new(compute),
        }
    }

    fn validate(&self, dashboard: &str) -> Result<(), String> {
        let key = self.key;
        if !valid_key(key) {
            return Err(format!(
                "panel: metric key {key:?} on dashboard {dashboard:?} must start with a lowercase letter and use only lowercase letters, digits and dashes"
            ));
        }
        if self.needs_ranges && self.ranges.is_empty() {
            return Err(format!(
                "panel: metric {key:?} on dashboard {dashboard:?} needs at least one range"
            ));
        }
        let mut seen = HashSet::new();
        for days in &self.ranges {
            if !(1..=MAX_RANGE_DAYS).contains(days) {
                return Err(format!(
                    "panel: metric {key:?} on dashboard {dashboard:?} has range {days}; ranges must be between 1 and {MAX_RANGE_DAYS} days"
                ));
            }
            if !seen.insert(*days) {
                return Err(format!(
                    "panel: metric {key:?} on dashboard {dashboard:?} repeats range {days}"
                ));
            }
        }
        if let Some(problem) = self.check.as_ref().and_then(|check| check()) {
            return Err(format!(
                "panel: metric {key:?} on dashboard {dashboard:?} {problem}"
            ));
        }

        Ok(())
    }

    fn chosen_range(&self, params: &HashMap<String, String>) -> Option<u32> {
        let first = *self.ranges.first()?;
        let chosen = params
            .get(&format!("range_{}", self.key))
            .and_then(|value| value.parse::<u32>().ok())
            .filter(|days| self.ranges.contains(days));

        Some(chosen.unwrap_or(first))
    }

    fn range_options(&self) -> Vec<Value> {
        self.ranges
            .iter()
            .map(|days| {
                let label = match days {
                    1 => "Today".to_owned(),
                    _ => format!("Last {days} days"),
                };

                json!({ "value": days, "label": label })
            })
            .collect()
    }

    async fn payload(
        &self,
        user: U,
        params: &HashMap<String, String>,
    ) -> laravel::Result<Option<Value>> {
        let days = self.chosen_range(params);
        let Some(mut payload) = (self.compute)(user, days).await? else {
            return Ok(None);
        };
        payload.insert("key".to_owned(), json!(self.key));
        payload.insert("label".to_owned(), json!(self.label));
        payload.insert("kind".to_owned(), json!(self.kind));
        if matches!(self.kind, "value" | "trend") {
            payload.insert("range".to_owned(), json!(days));
            payload.insert("ranges".to_owned(), Value::Array(self.range_options()));
        }

        Ok(Some(Value::Object(payload)))
    }
}

pub struct Dashboard<U> {
    pub(crate) key: &'static str,
    pub(crate) label: &'static str,
    pub(crate) icon: Option<&'static str>,
    metrics: Vec<Metric<U>>,
    live: bool,
}

impl<U> Clone for Dashboard<U> {
    fn clone(&self) -> Self {
        Self {
            key: self.key,
            label: self.label,
            icon: self.icon,
            metrics: self.metrics.clone(),
            live: self.live,
        }
    }
}

impl<U: Clone + Send + Sync + 'static> Dashboard<U> {
    pub fn new(key: &'static str, label: &'static str) -> Self {
        Self {
            key,
            label,
            icon: None,
            metrics: Vec::new(),
            live: true,
        }
    }

    pub fn live(mut self, on: bool) -> Self {
        self.live = on;

        self
    }

    pub fn icon(mut self, icon: &'static str) -> Self {
        self.icon = Some(icon);

        self
    }

    pub fn metric(mut self, metric: Metric<U>) -> Self {
        self.metrics.push(metric);

        self
    }

    pub fn validate(&self) -> Result<(), String> {
        let key = self.key;
        if !valid_key(key) {
            return Err(format!(
                "panel: dashboard key {key:?} must start with a lowercase letter and use only lowercase letters, digits and dashes"
            ));
        }
        let mut seen = HashSet::new();
        for metric in &self.metrics {
            metric.validate(key)?;
            if !seen.insert(metric.key) {
                return Err(format!(
                    "panel: two metrics on dashboard {key:?} use the key {:?}",
                    metric.key
                ));
            }
        }

        Ok(())
    }

    pub fn validate_all(dashboards: &[Dashboard<U>]) -> Result<(), String> {
        let mut seen = HashSet::new();
        for dashboard in dashboards {
            dashboard.validate()?;
            if !seen.insert(dashboard.key) {
                return Err(format!(
                    "panel: two dashboards use the key {:?}",
                    dashboard.key
                ));
            }
        }

        Ok(())
    }

    pub(crate) async fn metrics(
        &self,
        user: &U,
        params: &HashMap<String, String>,
    ) -> laravel::Result<Vec<Value>> {
        let mut metrics = Vec::new();
        for metric in &self.metrics {
            if let Some(payload) = metric.payload(user.clone(), params).await? {
                metrics.push(payload);
            }
        }

        Ok(metrics)
    }
}

fn midnight(day: Date) -> laravel::Result<Timestamp> {
    Ok(day.to_zoned_datetime(TimeZone::UTC)?.timestamp())
}

fn period_of(days: u32) -> laravel::Result<Period> {
    let today = laravel::now()
        .timestamp()
        .to_zoned_datetime(TimeZone::UTC)
        .date();
    let first = today.checked_sub((i64::from(days) - 1).days())?;

    Ok(Period {
        start: midnight(first)?,
        end: midnight(today.tomorrow()?)?,
    })
}

fn previous_period(period: Period) -> Period {
    Period {
        start: period.start - period.end.duration_since(period.start),
        end: period.start,
    }
}

pub(crate) struct Dashboards<U> {
    dashboards: Arc<Vec<Dashboard<U>>>,
    path: String,
}

impl<U> Clone for Dashboards<U> {
    fn clone(&self) -> Self {
        Self {
            dashboards: self.dashboards.clone(),
            path: self.path.clone(),
        }
    }
}

impl<U: Clone + Send + Sync + 'static> Dashboards<U> {
    pub(crate) fn new(dashboards: Vec<Dashboard<U>>, path: String) -> Self {
        Self {
            dashboards: Arc::new(dashboards),
            path,
        }
    }

    fn links(&self) -> Vec<Value> {
        self.dashboards
            .iter()
            .map(|dashboard| {
                json!({
                    "key": dashboard.key,
                    "label": dashboard.label,
                    "href": format!("{}/dashboards/{}", self.path, dashboard.key),
                })
            })
            .collect()
    }

    async fn render(
        &self,
        user: &U,
        shown: Option<&Dashboard<U>>,
        params: &HashMap<String, String>,
        live: &Live,
    ) -> laravel::Result<Page> {
        let mut props = json!({ "dashboard": null, "dashboards": self.links(), "metrics": [] });
        let Some(dashboard) = shown else {
            return Ok(inertia::render("Panel/Dashboard", props));
        };
        props["dashboard"] = json!({ "key": dashboard.key, "label": dashboard.label });
        props["metrics"] = Value::Array(dashboard.metrics(user, params).await?);
        let mut props = live::props_of(props);
        if live.on() && dashboard.live {
            live::mark(&mut props, live::CHANNEL, &["metrics"]);
        }

        Ok(inertia::render("Panel/Dashboard", props))
    }
}

#[derive(Deserialize)]
pub struct DashboardParams {
    key: String,
}

pub async fn home<U: Authenticatable>(
    auth: Auth<U>,
    dashboards: Inject<Dashboards<U>>,
    live: Inject<Live>,
    request: Request,
) -> laravel::Result<Page> {
    let user = signed_in(&auth).await?;

    dashboards
        .render(
            &user,
            dashboards.dashboards.first(),
            &query_params(&request),
            &live,
        )
        .await
}

pub async fn show<U: Authenticatable>(
    auth: Auth<U>,
    dashboards: Inject<Dashboards<U>>,
    live: Inject<Live>,
    Params(params): Params<DashboardParams>,
    request: Request,
) -> laravel::Result<Page> {
    let user = signed_in(&auth).await?;
    let Some(shown) = dashboards
        .dashboards
        .iter()
        .find(|dashboard| dashboard.key == params.key)
    else {
        laravel::abort!(404);
    };

    dashboards
        .render(&user, Some(shown), &query_params(&request), &live)
        .await
}
