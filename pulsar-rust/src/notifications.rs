use laravel::broadcast;
use laravel::db::Values;
use laravel::notification::{self, Receives};
use serde::{Deserialize, Serialize};
use serde_json::json;

pub(crate) const NOTIFIED_EVENT: &str = "panel.notified";

const DEFAULT_ICON: &str = "bell";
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
        if let Err(error) = broadcast::private(format!("panel.notifications.{user_id}"))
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
