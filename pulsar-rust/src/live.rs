use laravel::auth::{Auth, Authenticatable};
use laravel::broadcast::{self, Channels};
use laravel::container::Inject;
use laravel::event::{Dispatcher, Event};
use laravel::inertia::{LiveChannel, LiveListener, Props};
use laravel::model::{Created, Deleted, Updated};
use laravel::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::PanelConfig;
use crate::notifications::NotificationsOn;
use crate::resource::{Registry, Resource};

pub(crate) const EVENT: &str = "panel.changed";

pub(crate) const CHANNEL: &str = "panel";

#[derive(Clone, Default)]
pub(crate) struct Live {
    pub config: Option<Value>,
}

impl Live {
    pub(crate) fn new(config: &PanelConfig, enabled: bool, path: &str) -> Self {
        let reverb = config.broadcast_connection == "reverb" && !config.reverb_app_key.is_empty();
        if !enabled || !config.live || !reverb {
            return Self::default();
        }
        let scheme = match config.reverb_scheme.eq_ignore_ascii_case("https") {
            true => "https",
            false => "http",
        };

        Self {
            config: Some(json!({
                "key": config.reverb_app_key,
                "host": config.reverb_host,
                "port": config.reverb_port,
                "scheme": scheme,
                "auth_endpoint": format!("{path}/broadcasting/auth"),
            })),
        }
    }

    pub(crate) fn on(&self) -> bool {
        self.config.is_some()
    }
}

pub(crate) fn channel_of(key: &str) -> String {
    format!("{CHANNEL}.{key}")
}

pub(crate) fn mark(props: &mut Props, channel: &str, keys: &[&str]) {
    for key in keys {
        let Some(prop) = props.remove(key) else {
            continue;
        };
        props.insert(
            *key,
            prop.live([LiveListener::new(LiveChannel::private(channel), [EVENT])]),
        );
    }
}

pub(crate) fn props_of(value: Value) -> Props {
    let mut props = Props::new();
    if let Value::Object(map) = value {
        for (key, value) in map {
            props.insert(key, value);
        }
    }

    props
}

pub(crate) fn listen<R: Resource>(events: &mut Dispatcher) {
    events
        .listen(created::<R>)
        .listen(updated::<R>)
        .listen(deleted::<R>);
}

async fn created<R: Resource>(_event: Event<Created<R::Model>>) {
    changed(R::KEY).await;
}

async fn updated<R: Resource>(_event: Event<Updated<R::Model>>) {
    changed(R::KEY).await;
}

async fn deleted<R: Resource>(_event: Event<Deleted<R::Model>>) {
    changed(R::KEY).await;
}

async fn changed(key: &'static str) {
    for channel in [channel_of(key), CHANNEL.to_owned()] {
        if let Err(error) = broadcast::private(channel).send(EVENT, json!({})).await {
            laravel::report(error);
        }
    }
}

#[derive(Deserialize)]
struct ChannelKey {
    key: String,
}

pub(crate) fn channels<U: Authenticatable>() -> Channels {
    let mut channels = Channels::default();
    channels.private(CHANNEL, panel_channel::<U>);
    channels.private("panel.notifications.{user}", notifications_channel::<U>);
    channels.private("panel.{key}", resource_channel::<U>);

    channels
}

async fn panel_channel<U: Authenticatable>(auth: Auth<U>) -> laravel::Result<bool> {
    Ok(auth.user().await?.is_some())
}

#[derive(Deserialize)]
struct ChannelUser {
    user: String,
}

async fn notifications_channel<U: Authenticatable>(
    auth: Auth<U>,
    on: Inject<NotificationsOn>,
    Params(params): Params<ChannelUser>,
) -> laravel::Result<bool> {
    if !on.0 {
        return Ok(false);
    }
    let Some(user) = auth.user().await? else {
        return Ok(false);
    };

    Ok(crate::media::owner_of(&user) == params.user)
}

async fn resource_channel<U: Authenticatable>(
    auth: Auth<U>,
    resources: Inject<Registry<U>>,
    live: Inject<Live>,
    Params(params): Params<ChannelKey>,
) -> laravel::Result<bool> {
    let Some(user) = auth.user().await? else {
        return Ok(false);
    };
    let Some(resource) = resources.find(&params.key) else {
        return Ok(false);
    };
    if !live.on() || !resource.live() {
        return Ok(false);
    }

    resource.navigable(&user).await
}
