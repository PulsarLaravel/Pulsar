use std::time::Duration;

use laravel::auth::{Auth, Authenticatable};
use laravel::broadcast;
use laravel::db::{self, Builder, Values, col};
use laravel::http::{IntoResponse, Response};
use laravel::notification::{self, Receives};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::teams::Team;

pub(crate) const NOTIFIED_EVENT: &str = "panel.notified";

const DEFAULT_ICON: &str = "bell";

const LIST_LIMIT: u64 = 50;
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Info,
    Success,
    Warning,
    Error,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Success => "success",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotificationAction {
    pub label: String,
    pub url: String,
    pub new_tab: bool,
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub text: String,
    pub icon: Option<String>,
    #[serde(rename = "type")]
    pub kind: Kind,
    pub action: Option<NotificationAction>,
    pub team: Option<String>,
}

impl Message {
    pub fn validate(&self) -> Result<(), String> {
        if self.text.trim().is_empty() {
            return Err("panel: a notification needs text".to_owned());
        }
        let Some(action) = &self.action else {
            return Ok(());
        };
        if action.label.trim().is_empty() {
            return Err("panel: a notification action needs a label".to_owned());
        }
        if !safe_action_url(&action.url) {
            return Err(format!(
                "panel: notification action URL {:?} must start with / or http(s)://",
                action.url
            ));
        }

        Ok(())
    }
}
fn safe_action_url(url: &str) -> bool {
    if url
        .chars()
        .any(|c| c == '\\' || c < '\u{20}' || c == '\u{7f}')
    {
        return false;
    }
    if url.starts_with('/') {
        return !url.starts_with("//");
    }
    let lower = url.to_ascii_lowercase();

    lower.starts_with("http://") || lower.starts_with("https://")
}
#[derive(Clone, Copy)]
pub struct PanelChannel;

#[notification::channel(name = "panel")]
impl PanelChannel {
    async fn send(user_id: String, message: Message) -> laravel::Result<()> {
        let action = message.action.as_ref();
        laravel::db::table("panel_notifications")
            .insert(
                Values::new()
                    .set("id", laravel::str::uuid().to_string())
                    .set("user_id", user_id.clone())
                    .set(
                        "team_id",
                        message.team.clone().filter(|team| !team.is_empty()),
                    )
                    .set("type", message.kind.as_str())
                    .set(
                        "icon",
                        message
                            .icon
                            .clone()
                            .filter(|icon| !icon.is_empty())
                            .unwrap_or_else(|| DEFAULT_ICON.to_owned()),
                    )
                    .set("message", message.text.clone())
                    .set("action_label", action.map(|action| action.label.clone()))
                    .set("action_url", action.map(|action| action.url.clone()))
                    .set(
                        "action_new_tab",
                        action.is_some_and(|action| action.new_tab),
                    )
                    .set("read_at", None::<laravel::time::Timestamp>)
                    .set("created_at", laravel::now().timestamp()),
            )
            .await?;
        if let Err(error) = broadcast::private(channel(&user_id))
            .send_now(NOTIFIED_EVENT, json!({}))
            .await
        {
            laravel::report(error);
        }

        Ok(())
    }

    fn check(message: &Message) -> laravel::Result<()> {
        message.validate().map_err(laravel::Error::msg)
    }
}
pub struct Notification(pub Message);

#[laravel::notification]
impl<N: Receives<PanelChannel>> Notification {
    #[via(PanelChannel)]
    fn panel(&self, _user: &N) -> Message {
        self.0.clone()
    }
}
pub async fn notify<U: Receives<PanelChannel> + Sync>(
    user: &U,
    message: Message,
) -> laravel::Result<()> {
    notification::to(user).send(Notification(message)).await
}

/// Whether the panel has notifications on, registered so channel
/// authorization can refuse the user's channel when they're off.
#[derive(Clone, Copy, Default)]
pub(crate) struct NotificationsOn(pub bool);

/// The shared prop's poll interval: whole seconds, at least one.
pub(crate) fn poll_seconds(every: Duration) -> u64 {
    every.as_secs().max(1)
}

#[derive(db::FromRow)]
struct Stored {
    id: String,
    team_id: Option<String>,
    #[db(rename = "type")]
    kind: String,
    icon: String,
    message: String,
    action_label: Option<String>,
    action_url: Option<String>,
    action_new_tab: bool,
    read_at: Option<Timestamp>,
    created_at: Timestamp,
}

#[derive(Deserialize)]
pub(crate) struct NotificationParams {
    id: String,
}

fn own(user_id: &str) -> Builder {
    db::table("panel_notifications").filter(col("user_id").eq(user_id.to_owned()))
}

pub(crate) async fn unread(user_id: &str) -> laravel::Result<u64> {
    own(user_id).filter(col("read_at").is_null()).count().await
}

/// The user's private channel, without the `private-` prefix: the name the
/// channel rule authorizes and the shared prop hands the UI.
pub(crate) fn channel(user_id: &str) -> String {
    format!("panel.notifications.{user_id}")
}

/// The shared prop: where to fetch from, which channel pings the bell, how
/// many are unread and how often to poll.
pub(crate) async fn prop<U: Authenticatable>(
    user: Option<&U>,
    path: &str,
    poll_seconds: Option<u64>,
) -> laravel::Result<Value> {
    let (Some(user), Some(poll_seconds)) = (user, poll_seconds) else {
        return Ok(Value::Null);
    };
    let owner = crate::media::owner_of(user);
    let unread = unread(&owner).await?;

    Ok(json!({
        "url": format!("{path}/notifications"),
        "channel": channel(&owner),
        "unread": unread,
        "poll_seconds": poll_seconds,
    }))
}

async fn unread_response(user_id: &str) -> laravel::Result<Response> {
    Ok(Json(json!({ "unread": unread(user_id).await? })).into_response())
}

pub(crate) async fn list<U: Authenticatable>(auth: Auth<U>) -> laravel::Result<Response> {
    let user = crate::pages::signed_in(&auth).await?;
    let owner = crate::media::owner_of(&user);
    let rows: Vec<Stored> = own(&owner)
        .order_by(col("created_at").desc())
        .order_by(col("id").desc())
        .limit(LIST_LIMIT)
        .get()
        .await?;
    let teams = crate::tokens::team_labels(&user).await?;
    let listed: Vec<Value> = rows.iter().map(|row| present(row, &teams)).collect();

    Ok(Json(json!({ "unread": unread(&owner).await?, "notifications": listed })).into_response())
}

fn present(row: &Stored, teams: &[Team]) -> Value {
    let action = match (&row.action_label, &row.action_url) {
        (Some(label), Some(url)) => {
            json!({ "label": label, "url": url, "new_tab": row.action_new_tab })
        }
        _ => Value::Null,
    };
    let team = row
        .team_id
        .as_ref()
        .and_then(|id| teams.iter().find(|team| &team.id == id))
        .map_or(
            Value::Null,
            |team| json!({ "id": team.id, "label": team.label }),
        );

    json!({
        "id": row.id,
        "message": row.message,
        "icon": row.icon,
        "type": row.kind,
        "action": action,
        "team": team,
        "read": row.read_at.is_some(),
        "created_at": row.created_at.format("%Y-%m-%dT%H:%M:%SZ").to_string(),
    })
}

pub(crate) async fn read<U: Authenticatable>(
    auth: Auth<U>,
    Params(params): Params<NotificationParams>,
) -> laravel::Result<Response> {
    let user = crate::pages::signed_in(&auth).await?;
    let owner = crate::media::owner_of(&user);
    let mine = own(&owner).filter(col("id").eq(params.id));
    if mine.count().await? == 0 {
        laravel::abort!(404);
    }
    mine.filter(col("read_at").is_null())
        .update(Values::new().set("read_at", laravel::now().timestamp()))
        .await?;

    unread_response(&owner).await
}

pub(crate) async fn read_all<U: Authenticatable>(auth: Auth<U>) -> laravel::Result<Response> {
    let user = crate::pages::signed_in(&auth).await?;
    let owner = crate::media::owner_of(&user);
    own(&owner)
        .filter(col("read_at").is_null())
        .update(Values::new().set("read_at", laravel::now().timestamp()))
        .await?;

    unread_response(&owner).await
}

pub(crate) async fn delete<U: Authenticatable>(
    auth: Auth<U>,
    Params(params): Params<NotificationParams>,
) -> laravel::Result<Response> {
    let user = crate::pages::signed_in(&auth).await?;
    let owner = crate::media::owner_of(&user);
    let removed = own(&owner).filter(col("id").eq(params.id)).delete().await?;
    if removed == 0 {
        laravel::abort!(404);
    }

    unread_response(&owner).await
}

pub(crate) async fn clear<U: Authenticatable>(auth: Auth<U>) -> laravel::Result<Response> {
    let user = crate::pages::signed_in(&auth).await?;
    let owner = crate::media::owner_of(&user);
    own(&owner).delete().await?;

    unread_response(&owner).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_checks_the_action_url() {
        let cases = [
            ("/admin/x", true),
            ("https://example.com/x", true),
            ("http://example.com", true),
            ("HTTPS://example.com", true),
            ("//evil.com", false),
            ("/\\evil.com", false),
            ("/\t/evil.com", false),
            ("/a\nb", false),
            ("/a\x7fb", false),
            ("https://a.com/\\b", false),
            ("javascript:alert(1)", false),
            ("", false),
        ];
        for (url, ok) in cases {
            let message = Message {
                text: "Hi".into(),
                action: Some(NotificationAction {
                    label: "Go".into(),
                    url: url.into(),
                    new_tab: false,
                }),
                ..Message::default()
            };
            assert_eq!(message.validate().is_ok(), ok, "validate({url:?})");
        }
    }

    #[test]
    fn validate_needs_text_and_an_action_label() {
        let blank = Message {
            text: "  ".into(),
            ..Message::default()
        };
        assert!(blank.validate().is_err());
        let unlabelled = Message {
            text: "Hi".into(),
            action: Some(NotificationAction {
                label: " ".into(),
                url: "/x".into(),
                new_tab: false,
            }),
            ..Message::default()
        };
        assert!(unlabelled.validate().is_err());
    }
}
