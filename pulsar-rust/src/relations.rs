use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use laravel::auth::Authenticatable;
use laravel::model::{ComparableTo, Model};
use serde_json::{Value, json};

use crate::field::SelectOption;
use crate::resource::{BoxFuture, Resource};

#[derive(Default)]
pub(crate) struct Related {
    pub titles: HashMap<u64, String>,
    pub viewable: HashSet<u64>,
}

type RelatedLookup<U> =
    Arc<dyn for<'a> Fn(&'a U, Vec<u64>) -> BoxFuture<'a, laravel::Result<Related>> + Send + Sync>;
type ScopeCheck<U> =
    Arc<dyn for<'a> Fn(&'a U, u64) -> BoxFuture<'a, laravel::Result<bool>> + Send + Sync>;
type OptionsLookup<U> =
    Arc<dyn for<'a> Fn(&'a U) -> BoxFuture<'a, laravel::Result<Vec<SelectOption>>> + Send + Sync>;

pub(crate) struct Relation<U> {
    pub key: &'static str,
    pub related: RelatedLookup<U>,
    pub in_scope: ScopeCheck<U>,
    pub options: OptionsLookup<U>,
}

impl<U: Authenticatable> Relation<U> {
    pub fn to<R: Resource<User = U>>() -> Self
    where
        u64: ComparableTo<<R::Model as Model>::Key>,
    {
        Self {
            key: R::KEY,
            related: Arc::new(|user, ids| Box::pin(related_records::<R>(user, ids))),
            in_scope: Arc::new(|user, id| Box::pin(in_scope::<R>(user, id))),
            options: Arc::new(|user| Box::pin(scoped_options::<R>(user))),
        }
    }
}

impl<U> Relation<U> {
    pub fn href(&self, id: u64) -> String {
        format!("{}/resources/{}/{id}", crate::panel_path(), self.key)
    }
}

pub(crate) fn related_value(id: u64, related: &Related, href: String) -> Value {
    let Some(title) = related.titles.get(&id) else {
        return json!({ "id": id, "title": null, "href": null });
    };
    if !related.viewable.contains(&id) {
        return json!({ "id": id, "title": title, "href": null });
    }

    json!({ "id": id, "title": title, "href": href })
}

async fn related_records<R: Resource>(user: &R::User, ids: Vec<u64>) -> laravel::Result<Related>
where
    u64: ComparableTo<<R::Model as Model>::Key>,
{
    let mut related = Related::default();
    if ids.is_empty() {
        return Ok(related);
    }
    let records = R::scope(user, R::query())
        .await?
        .filter(<R::Model as Model>::META.key.is_in(ids))
        .get()
        .await?;
    for record in &records {
        let id = R::record_id(record);
        related.titles.insert(id, R::title(record));
        if R::view(user, record).await?.allowed() {
            related.viewable.insert(id);
        }
    }

    Ok(related)
}

async fn in_scope<R: Resource>(user: &R::User, id: u64) -> laravel::Result<bool>
where
    u64: ComparableTo<<R::Model as Model>::Key>,
{
    R::scope(user, R::query())
        .await?
        .filter(<R::Model as Model>::META.key.eq(id))
        .exists()
        .await
}

async fn scoped_options<R: Resource>(user: &R::User) -> laravel::Result<Vec<SelectOption>> {
    let records = R::scope(user, R::query()).await?.get().await?;
    let mut options: Vec<SelectOption> = records
        .iter()
        .map(|record| SelectOption {
            value: json!(R::record_id(record)),
            label: R::title(record),
        })
        .collect();
    options.sort_by(|left, right| left.label.cmp(&right.label));

    Ok(options)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HREF: &str = "/admin/resources/locations/1";

    #[test]
    fn related_value_outside_scope_has_no_title_or_link() {
        let value = related_value(1, &Related::default(), HREF.to_owned());

        assert_eq!(value, json!({ "id": 1, "title": null, "href": null }));
    }

    #[test]
    fn related_value_that_cannot_be_viewed_has_no_link() {
        let related = Related {
            titles: HashMap::from([(1, "Acme O'Hare Garage".to_owned())]),
            viewable: HashSet::new(),
        };

        let value = related_value(1, &related, HREF.to_owned());

        assert_eq!(
            value,
            json!({ "id": 1, "title": "Acme O'Hare Garage", "href": null })
        );
    }

    #[test]
    fn related_value_in_scope_links_to_the_record() {
        let related = Related {
            titles: HashMap::from([(1, "Acme O'Hare Garage".to_owned())]),
            viewable: HashSet::from([1]),
        };

        let value = related_value(1, &related, HREF.to_owned());

        assert_eq!(
            value,
            json!({ "id": 1, "title": "Acme O'Hare Garage", "href": HREF })
        );
    }
}
