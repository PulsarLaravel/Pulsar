use std::future::Future;
use std::marker::PhantomData;
use std::sync::Arc;

use laravel::auth::{Access, Authenticatable};
use laravel::db::{AnyTransaction, Builder, Condition, Json};
use laravel::model::{ComparableTo, Model, model};
use laravel::time::Timestamp;
use serde_json::{Map, Value};
use spatie_activitylog::{ActivityDraft, ActivityLog, LogOptions, ModelRef};

use crate::field::Field;
use crate::relations::{MorphTarget, Relation};
use crate::resource::{BoxFuture, Resource, column_labels};

pub const SOURCE: &str = "ui";

const HIDDEN: [&str; 2] = ["password", "remember_token"];

const BOOKKEEPING: [&str; 3] = ["id", "created_at", "updated_at"];

const VIEW: &str = "CREATE VIEW panel_activity AS
SELECT id, log_name, description, COALESCE(event, '') AS event,
       COALESCE(subject_type, '') AS subject_type,
       COALESCE(CAST(subject_id AS INTEGER), 0) AS subject_id,
       COALESCE(causer_type, '') AS causer_type,
       COALESCE(CAST(causer_id AS INTEGER), 0) AS causer_id,
       attribute_changes, properties, created_at
FROM activity_log";

const UNAUTHORIZED: &str = "This action is unauthorized.";

pub trait Activity: Send + Sync + 'static {
    type User: Authenticatable + Model;
    type Users: Resource<User = Self::User>;

    fn subjects() -> Vec<Subject<Self::User>>;

    fn allow(_user: &Self::User) -> impl Future<Output = laravel::Result<Access>> + Send {
        async { Ok(Access::from(true)) }
    }
}

type Visible<U> = Arc<dyn Fn(U) -> BoxFuture<'static, laravel::Result<Condition>> + Send + Sync>;

pub struct Subject<U> {
    key: &'static str,
    name: &'static str,
    morph: &'static str,
    relation: fn() -> Relation<U>,
    labels: Vec<(&'static str, &'static str)>,
    visible: Visible<U>,
}

pub fn subject<R: Resource>() -> Subject<R::User>
where
    u64: ComparableTo<<R::Model as Model>::Key>,
{
    let morph = <R::Model as Model>::META.morph;

    Subject {
        key: R::KEY,
        name: R::NAME,
        morph,
        relation: Relation::to::<R>,
        labels: column_labels::<R>(),
        visible: Arc::new(move |user: R::User| {
            Box::pin(async move {
                let ids = R::scope(&user, R::query())
                    .await?
                    .select_column(<R::Model as Model>::META.key);

                Ok(PanelActivity::subject_type.eq(morph) & PanelActivity::subject_id.is_in(ids))
            })
        }),
    }
}

#[model(table = "panel_activity")]
pub struct PanelActivity {
    pub id: u64,
    pub log_name: Option<String>,
    pub description: String,
    pub event: String,
    pub subject_type: String,
    pub subject_id: u64,
    pub causer_type: String,
    pub causer_id: u64,
    pub attribute_changes: Json<Value>,
    pub properties: Json<Value>,
    pub created_at: Timestamp,
}

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query(VIEW).unprepared().await?;

    Ok(())
}

pub fn options<R: Resource>() -> LogOptions {
    let attributes: Vec<&'static str> = column_labels::<R>()
        .into_iter()
        .map(|(attribute, _)| attribute)
        .filter(|attribute| !BOOKKEEPING.contains(attribute) && !HIDDEN.contains(attribute))
        .collect();

    LogOptions::defaults()
        .log_only(attributes)
        .log_only_dirty()
        .dont_log_empty_changes()
}

fn provenance() -> Vec<(&'static str, Value)> {
    let Some((source, tool)) = crate::tool_call() else {
        return vec![("source", Value::from(SOURCE))];
    };
    let mut properties = vec![("source", Value::from(source)), ("tool", Value::from(tool))];
    if let Some(conversation) = crate::tool_conversation() {
        properties.push(("conversation", Value::from(conversation)));
    }

    properties
}

pub fn annotate<C: Activity>(draft: &mut ActivityDraft) {
    if !crate::in_panel() {
        return;
    }
    for (key, value) in provenance() {
        draft.properties.insert(key.to_owned(), value);
    }
    if draft.causer.is_some() {
        return;
    }
    if let Some(id) = crate::panel_user_id() {
        draft.causer = Some(ModelRef::new(<C::User as Model>::META.morph, id));
    }
}

pub fn field<C: Activity, M: Model>() -> Field<M, C::User>
where
    u64: ComparableTo<<<C::Users as Resource>::Model as Model>::Key>,
{
    Field::morph_many::<ActivityResource<C>>("Activity", "subject")
}

pub(crate) async fn log_action<C: Activity>(
    user: C::User,
    resource: &'static str,
    label: &'static str,
    action: &'static str,
    id: u64,
) -> laravel::Result<()> {
    let Some(subject) = C::subjects()
        .into_iter()
        .find(|subject| subject.key == resource)
    else {
        return Ok(());
    };
    let logger = laravel::resolve::<ActivityLog>().await?;
    let mut entry = logger
        .activity()
        .on(ModelRef::new(subject.morph, id))
        .by(ModelRef::of(&user))
        .event("run")
        .with_property("action", action);
    for (key, value) in provenance() {
        entry = entry.with_property(key, value);
    }
    entry.log(format!("Ran {label}")).await?;

    Ok(())
}

pub struct ActivityResource<C>(PhantomData<fn() -> C>);

impl<C: Activity> Resource for ActivityResource<C>
where
    u64: ComparableTo<<<C::Users as Resource>::Model as Model>::Key>,
{
    type Model = PanelActivity;
    type User = C::User;

    const KEY: &'static str = "activity";
    const LABEL: &'static str = "Activity";
    const ADMIN: bool = true;
    const ICON: Option<&'static str> = Some("history");
    const NAME: &'static str = "Activity";

    fn fields() -> Vec<Field<PanelActivity, C::User>> {
        let subjects = C::subjects();
        let mut subject = Field::morph_to(
            "Subject",
            PanelActivity::subject_type,
            PanelActivity::subject_id,
        );
        for each in &subjects {
            subject = subject.morph_target(MorphTarget {
                value: each.morph,
                label: each.name,
                relation: (each.relation)(),
            });
        }
        let labels: Vec<(&'static str, Vec<(&'static str, &'static str)>)> = subjects
            .iter()
            .map(|each| (each.morph, each.labels.clone()))
            .collect();

        vec![
            Field::datetime("When", PanelActivity::created_at),
            Field::badge("Event", PanelActivity::event)
                .map([
                    ("created", "success"),
                    ("updated", "info"),
                    ("deleted", "danger"),
                    ("run", "neutral"),
                ])
                .filterable(),
            Field::text("Description", PanelActivity::description),
            subject,
            Field::belongs_to::<C::Users>("Causer", PanelActivity::causer_id).filterable(),
            Field::text_input("Changes", "changes").computed(move |record: &PanelActivity| {
                let labels = labels
                    .iter()
                    .find(|(morph, _)| *morph == record.subject_type)
                    .map(|(_, labels)| labels.as_slice())
                    .unwrap_or_default();

                Value::from(summarize(&record.attribute_changes.0, labels))
            }),
        ]
    }

    fn query() -> Builder<PanelActivity> {
        PanelActivity::query()
    }

    fn record_id(record: &PanelActivity) -> u64 {
        record.id
    }

    fn title(record: &PanelActivity) -> String {
        record.description.clone()
    }

    async fn scope(
        user: &C::User,
        query: Builder<PanelActivity>,
    ) -> laravel::Result<Builder<PanelActivity>> {
        let mut visible = PanelActivity::id.eq(0_u64) & PanelActivity::id.ne(0_u64);
        for subject in C::subjects() {
            visible |= (subject.visible)(user.clone()).await?;
        }

        Ok(query.filter(visible))
    }

    async fn view_any(user: &C::User) -> laravel::Result<Access> {
        C::allow(user).await
    }

    async fn create(_user: &C::User) -> laravel::Result<Access> {
        Ok(Access::deny(UNAUTHORIZED))
    }

    async fn view(user: &C::User, _record: &PanelActivity) -> laravel::Result<Access> {
        C::allow(user).await
    }

    async fn update(_user: &C::User, _record: &PanelActivity) -> laravel::Result<Access> {
        Ok(Access::deny(UNAUTHORIZED))
    }

    async fn delete(_user: &C::User, _record: &PanelActivity) -> laravel::Result<Access> {
        Ok(Access::deny(UNAUTHORIZED))
    }
}

pub(crate) fn summarize(changes: &Value, labels: &[(&'static str, &'static str)]) -> String {
    let Some(document) = changes.as_object() else {
        return String::new();
    };
    let empty = Map::new();
    let current = document
        .get("attributes")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let old = document
        .get("old")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let mut keys: Vec<&String> = current.keys().chain(old.keys()).collect();
    keys.sort();
    keys.dedup();

    keys.into_iter()
        .map(|key| {
            let label = labels
                .iter()
                .find(|(attribute, _)| attribute == key)
                .map_or(key.as_str(), |(_, label)| label);
            match (old.get(key), current.get(key)) {
                (Some(before), Some(after)) => {
                    format!("{label}: {} → {}", display(before), display(after))
                }
                (None, Some(after)) => format!("{label}: {}", display(after)),
                (Some(before), None) => format!("{label}: {}", display(before)),
                (None, None) => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join("; ")
}

fn display(value: &Value) -> String {
    match value {
        Value::Null => "empty".to_owned(),
        Value::String(text) if text.is_empty() => "empty".to_owned(),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::summarize;

    #[test]
    fn summary_shows_old_and_new_values_by_label() {
        let changes = json!({
            "attributes": { "mileage": 9100, "status": "out", "notes": null },
            "old": { "mileage": 8250, "status": "available", "notes": "Fine" },
        });

        let summary = summarize(&changes, &[("mileage", "Mileage"), ("status", "Status")]);

        assert_eq!(
            summary,
            "Mileage: 8250 → 9100; notes: Fine → empty; Status: available → out"
        );
    }

    #[test]
    fn summary_of_a_create_lists_new_values() {
        let changes = json!({ "attributes": { "name": "Acme", "active": true, "rate": 12.5 } });

        assert_eq!(
            summarize(&changes, &[("name", "Name")]),
            "active: true; Name: Acme; rate: 12.5"
        );
    }

    #[test]
    fn summary_of_nothing_is_empty() {
        assert_eq!(summarize(&json!([]), &[]), "");
    }
}
