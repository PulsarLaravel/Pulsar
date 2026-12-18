use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use laravel::auth::Authenticatable;
use laravel::model::{Column, ComparableTo, Model};
use serde_json::{Value, json};

use crate::field::{SelectOption, qualified};
use crate::resource::{BoxFuture, Link, Resource, relation_index};

#[derive(Default)]
pub(crate) struct Related {
    pub titles: HashMap<u64, String>,
    pub viewable: HashSet<u64>,
}

type RelatedLookup<U> =
    Arc<dyn for<'a> Fn(&'a U, Vec<u64>) -> BoxFuture<'a, laravel::Result<Related>> + Send + Sync>;
type ScopeCheck<U> =
    Arc<dyn for<'a> Fn(&'a U, u64) -> BoxFuture<'a, laravel::Result<bool>> + Send + Sync>;
pub(crate) type OptionsLookup<U> =
    Arc<dyn for<'a> Fn(&'a U) -> BoxFuture<'a, laravel::Result<Vec<SelectOption>>> + Send + Sync>;

type ListedCheck<U> =
    Arc<dyn for<'a> Fn(&'a U) -> BoxFuture<'a, laravel::Result<bool>> + Send + Sync>;
type RelationIndex<U> =
    Arc<dyn Fn(U, RelationQuery) -> BoxFuture<'static, laravel::Result<Value>> + Send + Sync>;

pub(crate) struct RelationQuery {
    pub parent_id: u64,
    pub search: String,
    pub page: u64,
    pub sort: Option<String>,
    pub direction: Option<String>,
    pub via: &'static str,
}

#[derive(Default)]
pub struct RelationParams(HashMap<String, String>);

impl RelationParams {
    pub fn new(query: HashMap<String, String>) -> Self {
        Self(query)
    }

    pub fn search(&self, name: &str) -> String {
        self.0
            .get(&format!("{name}_search"))
            .cloned()
            .unwrap_or_default()
    }

    pub fn sort(&self, name: &str) -> Option<String> {
        self.0.get(&format!("{name}_sort")).cloned()
    }

    pub fn direction(&self, name: &str) -> Option<String> {
        self.0.get(&format!("{name}_direction")).cloned()
    }

    pub fn page(&self, name: &str) -> u64 {
        self.0
            .get(&format!("{name}_page"))
            .and_then(|text| page_number(text))
            .unwrap_or(1)
    }
}

pub(crate) fn page_number(text: &str) -> Option<u64> {
    text.parse::<u64>().ok().filter(|page| *page >= 1)
}

#[derive(Clone)]
pub struct Via {
    pub(crate) key: String,
    pub(crate) id: u64,
}

type BootCheck = Arc<dyn Fn(&str, &str) -> Option<String> + Send + Sync>;

pub(crate) struct Children<U> {
    pub key: &'static str,
    pub check: BootCheck,
    pub listed: ListedCheck<U>,
    pub index: RelationIndex<U>,
}

pub(crate) struct MorphTarget<U> {
    pub value: &'static str,
    pub label: &'static str,
    pub relation: Relation<U>,
}

pub(crate) struct MorphColumns<M, U> {
    pub type_column: &'static str,
    pub id_column: &'static str,
    pub targets: Vec<MorphTarget<U>>,
    pub type_of: Arc<dyn Fn(&M) -> String + Send + Sync>,
    pub id_of: Arc<dyn Fn(&M) -> u64 + Send + Sync>,
}

impl<M, U> MorphColumns<M, U> {
    pub fn target(&self, value: &str) -> Option<&MorphTarget<U>> {
        self.targets.iter().find(|target| target.value == value)
    }

    pub fn value_for(&self, parent: &str) -> Option<&'static str> {
        self.targets
            .iter()
            .find(|target| target.relation.key == parent)
            .map(|target| target.value)
    }
}

impl<U: Authenticatable> Children<U> {
    pub fn of<R: Resource<User = U>, K>(back: Column<R::Model, K>) -> Self
    where
        Column<R::Model, K>: Copy + Send + Sync + 'static,
        u64: ComparableTo<<R::Model as Model>::Key>,
    {
        let foreign_key = back.name();

        Self {
            key: R::KEY,
            check: Arc::new(move |parent, attribute| {
                let points_back = R::fields().iter().any(|field| {
                    field.attribute == foreign_key
                        && field
                            .relation()
                            .is_some_and(|relation| relation.key == parent)
                });
                if points_back {
                    return None;
                }

                Some(has_many_error(parent, attribute, R::KEY, foreign_key))
            }),
            listed: Arc::new(|user| {
                Box::pin(async move { Ok(R::view_any(user).await?.allowed()) })
            }),
            index: Arc::new(move |user, query| {
                let link = Link {
                    hide: foreign_key,
                    same_on_every_row: vec![foreign_key],
                    conditions: vec![qualified::<R::Model>(foreign_key).eq(query.parent_id)],
                    creatable: true,
                };

                Box::pin(relation_index::<R>(user, query, link))
            }),
        }
    }

    pub fn morph<R: Resource<User = U>>(name: &'static str) -> Self {
        Self {
            key: R::KEY,
            check: Arc::new(move |parent, attribute| {
                let lists = R::fields().iter().any(|field| {
                    field.attribute == name
                        && field
                            .morph()
                            .is_some_and(|morph| morph.value_for(parent).is_some())
                });
                if lists {
                    return None;
                }

                Some(morph_many_error(parent, attribute, R::KEY, name))
            }),
            listed: Arc::new(|user| {
                Box::pin(async move { Ok(R::view_any(user).await?.allowed()) })
            }),
            index: Arc::new(move |user, query| {
                Box::pin(async move {
                    let link = morph_link::<R>(name, &query)?;

                    relation_index::<R>(user, query, link).await
                })
            }),
        }
    }
}

fn morph_link<R: Resource>(name: &'static str, query: &RelationQuery) -> laravel::Result<Link> {
    let fields = R::fields();
    let columns = fields
        .iter()
        .filter(|field| field.attribute == name)
        .find_map(|field| field.morph())
        .and_then(|morph| {
            morph
                .value_for(query.via)
                .map(|value| (morph.type_column, morph.id_column, value))
        });
    let Some((type_column, id_column, value)) = columns else {
        return Err(laravel::Error::msg(morph_many_error(
            query.via,
            name,
            R::KEY,
            name,
        )));
    };

    Ok(Link {
        hide: name,
        same_on_every_row: vec![type_column, id_column],
        conditions: vec![
            qualified::<R::Model>(type_column).eq(value),
            qualified::<R::Model>(id_column).eq(query.parent_id),
        ],
        creatable: false,
    })
}

pub(crate) fn morph_many_error(parent: &str, attribute: &str, target: &str, name: &str) -> String {
    format!(
        "panel: field {attribute:?} on {parent:?} needs a MorphTo {name:?} on {target:?} that lists {parent:?}"
    )
}

pub(crate) fn morph_type_error(owner: &str, value: &str, target: &str) -> String {
    format!("panel: morph type {value:?} on {owner:?} maps to unknown resource {target:?}")
}

pub(crate) fn has_many_error(
    parent: &str,
    attribute: &str,
    target: &str,
    foreign_key: &str,
) -> String {
    format!(
        "panel: field {attribute:?} on {parent:?} needs a BelongsTo on {target:?}.{foreign_key:?} pointing back at {parent:?}"
    )
}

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
        .map(|record| SelectOption::new(json!(R::record_id(record)), R::title(record)))
        .collect();
    options.sort_by(|left, right| left.label.cmp(&right.label));

    Ok(options)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HREF: &str = "/admin/resources/locations/1";

    #[test]
    fn has_many_without_a_back_pointing_belongs_to_names_both_sides() {
        assert_eq!(
            has_many_error("locations", "cars", "cars", "location_id"),
            r#"panel: field "cars" on "locations" needs a BelongsTo on "cars"."location_id" pointing back at "locations""#
        );
    }

    #[test]
    fn morph_many_without_a_matching_morph_to_names_both_sides() {
        assert_eq!(
            morph_many_error(
                "cars",
                "unavailabilities",
                "unavailabilities",
                "unavailable"
            ),
            r#"panel: field "unavailabilities" on "cars" needs a MorphTo "unavailable" on "unavailabilities" that lists "cars""#
        );
    }

    #[test]
    fn morph_type_of_an_unregistered_resource_names_it() {
        assert_eq!(
            morph_type_error("unavailabilities", "car", "carz"),
            r#"panel: morph type "car" on "unavailabilities" maps to unknown resource "carz""#
        );
    }

    #[test]
    fn relation_pages_are_forgiving() {
        let params = RelationParams::new(HashMap::from([
            ("cars_page".to_owned(), "abc".to_owned()),
            ("drivers_page".to_owned(), "3".to_owned()),
        ]));

        assert_eq!(params.page("cars"), 1);
        assert_eq!(params.page("drivers"), 3);
        assert_eq!(params.page("locations"), 1);
    }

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
