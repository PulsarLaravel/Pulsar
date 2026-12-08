use laravel::broadcast;
use laravel::db;
use laravel::notification;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use panel::{Kind, Message, NotificationAction};

use app::models::User;
use app::seeders;

#[derive(Debug, db::FromRow)]
struct Stored {
    id: String,
    user_id: String,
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

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

async fn stored() -> laravel::Result<Vec<Stored>> {
    db::table("panel_notifications").order_by("created_at").get().await
}

#[laravel::test]
async fn sending_a_panel_notification_stores_it_for_the_user(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let before = laravel::now().timestamp();

    notification::to(&admin)
        .send(panel::Notification(Message {
            text: "Export ready".into(),
            kind: Kind::Success,
            action: Some(NotificationAction {
                label: "Download".into(),
                url: "/admin/exports/1".into(),
                new_tab: true,
            }),
            team: Some("7".into()),
            ..Message::default()
        }))
        .await?;

    let rows = stored().await?;
    assert_eq!(rows.len(), 1, "{rows:?}");
    let row = &rows[0];
    assert_eq!(row.id.len(), 36, "{row:?}");
    assert_eq!(row.user_id, admin.id.to_string());
    assert_eq!(row.team_id.as_deref(), Some("7"));
    assert_eq!(row.kind, "success");
    assert_eq!(row.icon, "bell");
    assert_eq!(row.message, "Export ready");
    assert_eq!(row.action_label.as_deref(), Some("Download"));
    assert_eq!(row.action_url.as_deref(), Some("/admin/exports/1"));
    assert!(row.action_new_tab);
    assert!(row.read_at.is_none());
    assert!(row.created_at.as_second() >= before.as_second(), "{row:?}");
    Ok(())
}

#[laravel::test]
async fn a_plain_message_stores_the_defaults(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    panel::notify(
        &admin,
        Message {
            text: "Hello".into(),
            ..Message::default()
        },
    )
    .await?;

    let rows = stored().await?;
    assert_eq!(rows.len(), 1, "{rows:?}");
    let row = &rows[0];
    assert_eq!((row.kind.as_str(), row.icon.as_str()), ("info", "bell"));
    assert!(row.team_id.is_none() && row.action_label.is_none() && row.action_url.is_none());
    assert!(!row.action_new_tab);
    Ok(())
}

#[laravel::test]
async fn sending_pings_the_users_channel_immediately(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    panel::notify(
        &admin,
        Message {
            text: "Hello".into(),
            ..Message::default()
        },
    )
    .await?;

    let sent = broadcasts.broadcast_named("panel.notified");
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(!sent[0].queued, "panel.notified was queued, want it sent now");
    assert_eq!(sent[0].channels, [format!("private-panel.notifications.{}", admin.id)]);
    assert_eq!(sent[0].payload, serde_json::json!({}));
    Ok(())
}

#[laravel::test]
async fn a_javascript_action_url_is_rejected(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let sent = panel::notify(
        &admin,
        Message {
            text: "Click me".into(),
            action: Some(NotificationAction {
                label: "Go".into(),
                url: "javascript:alert(1)".into(),
                new_tab: false,
            }),
            ..Message::default()
        },
    )
    .await;

    assert!(sent.is_err(), "notify returned Ok, want an error");
    assert!(stored().await?.is_empty());
    assert!(broadcasts.broadcast_named("panel.notified").is_empty());
    Ok(())
}

#[laravel::test]
async fn a_queued_notification_goes_through_the_panel_channel(app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    notification::to(&admin)
        .queue(panel::Notification(Message {
            text: "Later".into(),
            ..Message::default()
        }))
        .await?;

    notifications.assert_sent_to_where::<panel::Notification>(&admin, |sent| {
        sent.queued() && sent.notification().0.text == "Later"
    });
    Ok(())
}
