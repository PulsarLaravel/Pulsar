use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use laravel::auth::Authenticatable;
use laravel::inertia::Props;
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use crate::resource::Registry;

pub type Share = Arc<
    dyn for<'a> Fn(
            &'a Request,
        )
            -> Pin<Box<dyn Future<Output = laravel::Result<Map<String, Value>>> + Send + 'a>>
        + Send
        + Sync,
>;

pub type Describe<U> = Arc<dyn Fn(&U) -> Value + Send + Sync>;

pub struct Shared<U> {
    pub name: String,
    pub path: String,
    pub tokens: bool,
    pub ai: bool,
    pub describe: Option<Describe<U>>,
    pub share: Option<Share>,
    pub resources: Registry<U>,
    pub dashboards: Vec<(&'static str, &'static str, Option<&'static str>)>,
    pub live: Option<Value>,
    pub notification_poll_seconds: Option<u64>,
}

impl<U: Authenticatable> Shared<U> {
    pub async fn props(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<U> = request.user().await?;
        let navigation = self.navigation(user.as_ref()).await?;
        let notifications =
            crate::notifications::prop(user.as_ref(), &self.path, self.notification_poll_seconds)
                .await?;
        let user = match (&user, &self.describe) {
            (Some(user), Some(describe)) => describe(user),
            _ => Value::Null,
        };

        let app = match &self.share {
            Some(share) => share(request).await?,
            None => Map::new(),
        };

        let mut props = Props::new();
        for (key, value) in app {
            props.insert(key, value);
        }
        let ai_url = match self.ai {
            true => json!(format!("{}/ai", self.path)),
            false => Value::Null,
        };
        let tokens_url = match self.tokens {
            true => json!(format!("{}/tokens", self.path)),
            false => Value::Null,
        };
        props.insert(
            "panel",
            json!({ "name": self.name, "path": self.path, "tokens_url": tokens_url, "ai_url": ai_url, "live": self.live }),
        );
        props.insert("auth", json!({ "user": user }));
        props.insert("navigation", Value::Array(navigation));
        props.insert("team", crate::teams::shared_teams());
        props.insert("notifications", notifications);

        Ok(props)
    }

    async fn navigation(&self, user: Option<&U>) -> laravel::Result<Vec<Value>> {
        let Some(user) = user else {
            return Ok(Vec::new());
        };

        let mut items = Vec::new();
        for (index, (key, label, icon)) in self.dashboards.iter().enumerate() {
            let href = match index {
                0 => self.path.clone(),
                _ => format!("{}/dashboards/{key}", self.path),
            };
            items.push(json!({
                "key": format!("dashboard-{key}"),
                "label": label,
                "href": href,
                "section": "dashboards",
                "group": null,
                "icon": icon,
            }));
        }
        for resource in self.resources.iter() {
            if !resource.navigable(user).await? {
                continue;
            }
            let key = resource.key();
            items.push(json!({
                "key": key,
                "label": resource.label(),
                "href": format!("{}/resources/{key}", self.path),
                "section": if resource.admin() { "admin" } else { "resources" },
                "group": resource.group(),
                "icon": resource.icon(),
            }));
        }

        Ok(items)
    }
}
