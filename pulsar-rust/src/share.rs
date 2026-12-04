use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use laravel::auth::Authenticatable;
use laravel::inertia::Props;
use laravel::prelude::*;
use serde_json::{Map, Value, json};

pub type Share = Arc<
    dyn for<'a> Fn(&'a Request) -> Pin<Box<dyn Future<Output = laravel::Result<Map<String, Value>>> + Send + 'a>>
        + Send
        + Sync,
>;

pub type Describe<U> = Arc<dyn Fn(&U) -> Value + Send + Sync>;

pub struct Shared<U> {
    pub name: String,
    pub path: String,
    pub describe: Option<Describe<U>>,
    pub share: Option<Share>,
}

impl<U: Authenticatable> Shared<U> {
    pub async fn props(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<U> = request.user().await?;
        let user = match (user, &self.describe) {
            (Some(user), Some(describe)) => describe(&user),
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
        props.insert("panel", json!({ "name": self.name, "path": self.path }));
        props.insert("auth", json!({ "user": user }));
        props.insert("navigation", json!([]));

        Ok(props)
    }
}
