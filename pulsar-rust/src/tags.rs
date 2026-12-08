use laravel::db::{Builder, col};
use laravel::model::Model;
use serde_json::Value;
use spatie_tags::{Tag, Taggable, Tags};

use crate::field::{Field, SelectOption, qualified};
use crate::filter::Filter;
use crate::resource::Resource;

const LOCALE: &str = "en";

const ASSIGNMENTS: &str = "taggables";

pub fn field<R: Resource>(
    label: &'static str,
    name: &'static str,
    tag_type: &'static str,
) -> Field<R::Model, R::User> {
    Field::tags(
        label,
        name,
        move |_user: R::User| async move {
            Ok(vocabulary(tag_type)
                .await?
                .into_iter()
                .map(|tag| name_of(&tag))
                .collect())
        },
        move |_user: R::User, record: R::Model| async move {
            let morph = <R::Model as Model>::META.morph;
            let id = owner_id::<R>(&record)?;
            let attached = Taggable::new(morph, id)
                .tags_with_type(Some(tag_type))
                .get()
                .await?;

            Ok(attached.iter().map(name_of).collect())
        },
        move |_user: R::User, record: R::Model, names: Vec<String>| async move {
            let morph = <R::Model as Model>::META.morph;
            let id = owner_id::<R>(&record)?;
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            Taggable::new(morph, id)
                .sync_names_with_type(&Tags::new(LOCALE)?, &names, Some(tag_type))
                .await?;

            Ok(())
        },
    )
}

pub fn filter<R: Resource>(
    key: &'static str,
    label: &'static str,
    tag_type: &'static str,
) -> Filter<R::Model, R::User> {
    Filter::select_from(
        key,
        label,
        move || async move {
            Ok(vocabulary(tag_type)
                .await?
                .iter()
                .map(|tag| SelectOption::new(Value::from(tag.id), name_of(tag)))
                .collect())
        },
        |_user: &R::User, query: Builder<R::Model>, selected: &str| {
            let tag = selected.parse::<i64>().unwrap_or(0);
            let owners = laravel::db::table(ASSIGNMENTS)
                .select(["taggable_id"])
                .filter(col("taggable_type").eq(<R::Model as Model>::META.morph))
                .filter(col("tag_id").eq(tag));

            query.filter(qualified::<R::Model>(<R::Model as Model>::META.key.name()).is_in(owners))
        },
    )
}

pub fn listen<M>(events: &mut laravel::event::Dispatcher)
where
    M: Model<Key = u64> + Clone + Send + Sync + 'static,
{
    events.listen(
        |event: laravel::event::Event<laravel::model::Deleted<M>>| async move {
            let id = i64::try_from(*M::META.key.get(&event.model)).map_err(|_| {
                laravel::Error::msg("panel: a tagged record's id doesn't fit an i64")
            })?;
            Taggable::new(M::META.morph, id).detach_all().await?;

            Ok(())
        },
    );
}

async fn vocabulary(tag_type: &str) -> laravel::Result<Vec<Tag>> {
    Tags::<Tag>::with_type(Some(tag_type)).get().await
}

fn name_of(tag: &Tag) -> String {
    tag.name
        .0
        .get(LOCALE)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn owner_id<R: Resource>(record: &R::Model) -> laravel::Result<i64> {
    i64::try_from(R::record_id(record))
        .map_err(|_| laravel::Error::msg("panel: a tagged record's id doesn't fit an i64"))
}
