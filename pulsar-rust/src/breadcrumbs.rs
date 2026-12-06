use std::sync::Arc;

use serde_json::{Value, json};

use crate::relations::Via;
use crate::resource::{ErasedResource, Registry};

const DEPTH: usize = 5;

#[derive(Clone, Default)]
pub struct RecordCrumb {
    pub(crate) title: String,
    pub(crate) parent: Option<u64>,
}

pub(crate) fn linked(label: &str, href: String) -> Value {
    json!({ "label": label, "href": href })
}

pub(crate) fn current(label: &str) -> Value {
    json!({ "label": label, "href": null })
}

fn record_href(key: &str, id: u64) -> String {
    format!("{}/resources/{key}/{id}", crate::panel_path())
}

pub(crate) async fn index_crumb<U>(
    resource: &dyn ErasedResource<U>,
    user: &U,
) -> laravel::Result<Value> {
    if !resource.navigable(user).await? {
        return Ok(current(resource.label()));
    }

    Ok(linked(
        resource.label(),
        format!("{}/resources/{}", crate::panel_path(), resource.key()),
    ))
}

async fn record_trail<U>(
    resources: &Registry<U>,
    resource: Arc<dyn ErasedResource<U>>,
    user: &U,
    id: u64,
    start: RecordCrumb,
) -> laravel::Result<Vec<Value>> {
    let mut trail = vec![linked(&start.title, record_href(resource.key(), id))];
    let mut top = resource;
    let mut source = start;
    for _ in 0..DEPTH {
        let Some(parent_id) = source.parent else {
            break;
        };
        let Some(key) = top.parent_key() else {
            break;
        };
        let Some(parent) = resources.find(key) else {
            break;
        };
        let Some(loaded) = parent.load_crumb(user, parent_id).await? else {
            break;
        };
        trail.insert(
            0,
            linked(&loaded.title, record_href(parent.key(), parent_id)),
        );
        top = parent;
        source = loaded;
    }
    trail.insert(0, index_crumb(top.as_ref(), user).await?);

    Ok(trail)
}

pub(crate) async fn detail<U>(
    resources: &Registry<U>,
    resource: Arc<dyn ErasedResource<U>>,
    user: &U,
    id: u64,
    crumb: RecordCrumb,
) -> laravel::Result<Vec<Value>> {
    let title = crumb.title.clone();
    let mut trail = record_trail(resources, resource, user, id, crumb).await?;
    trail.pop();
    trail.push(current(&title));

    Ok(trail)
}

pub(crate) async fn edit<U>(
    resources: &Registry<U>,
    resource: Arc<dyn ErasedResource<U>>,
    user: &U,
    id: u64,
    crumb: RecordCrumb,
) -> laravel::Result<Vec<Value>> {
    let mut trail = record_trail(resources, resource, user, id, crumb).await?;
    trail.push(current("Edit"));

    Ok(trail)
}

pub(crate) async fn create<U>(
    resources: &Registry<U>,
    resource: Arc<dyn ErasedResource<U>>,
    user: &U,
    via: Option<&Via>,
) -> laravel::Result<Vec<Value>> {
    let label = current(&format!("New {}", resource.singular_label().to_lowercase()));
    if let Some(via) = via
        && let Some(parent) = resources.find(&via.key)
        && let Some(crumb) = parent.load_crumb(user, via.id).await?
    {
        let mut trail = record_trail(resources, parent, user, via.id, crumb).await?;
        trail.push(label);

        return Ok(trail);
    }

    Ok(vec![index_crumb(resource.as_ref(), user).await?, label])
}

pub(crate) fn return_path(raw: &str) -> Option<&str> {
    if !raw.starts_with(&format!("{}/", crate::panel_path())) {
        return None;
    }
    if raw.contains("//") || raw.contains(':') || raw.contains('\\') {
        return None;
    }

    Some(raw)
}

pub(crate) fn parent_loop_error(
    parents: &[(&'static str, Option<&'static str>)],
) -> Option<String> {
    let parent_of = |key: &str| {
        parents
            .iter()
            .find(|(resource, _)| *resource == key)
            .and_then(|(_, parent)| *parent)
    };
    for (start, _) in parents {
        let mut seen = vec![*start];
        let mut current = *start;
        while let Some(next) = parent_of(current) {
            if seen.contains(&next) {
                return Some(format!(
                    "panel: the parent fields of {start:?} loop back to it"
                ));
            }
            seen.push(next);
            current = next;
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parent_loop_fails_boot() {
        let parents = [("cars", Some("locations")), ("locations", Some("cars"))];

        assert_eq!(
            parent_loop_error(&parents).as_deref(),
            Some(r#"panel: the parent fields of "cars" loop back to it"#)
        );
    }

    #[test]
    fn a_parent_chain_without_a_loop_boots() {
        let parents = [
            ("vehicles", Some("locations")),
            ("locations", Some("companies")),
            ("companies", None),
        ];

        assert_eq!(parent_loop_error(&parents), None);
    }
}
