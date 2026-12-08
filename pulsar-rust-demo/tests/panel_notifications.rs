use std::time::Duration;

use laravel::broadcast;
use laravel::db;
use laravel::notification;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use panel::{Kind, Message, NotificationAction};
use serde_json::{Value, json};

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

const REVERB: [(&str, &str); 7] = [
    ("BROADCAST_CONNECTION", "reverb"),
    ("REVERB_APP_ID", "pulsar"),
    ("REVERB_APP_KEY", "pulsar-key"),
    ("REVERB_APP_SECRET", "pulsar-secret"),
    ("REVERB_HOST", "localhost"),
    ("REVERB_PORT", "8080"),
    ("REVERB_SCHEME", "http"),
];

fn live_app() -> Application {
    app::testing::configure().with_envs(REVERB).create()
}

fn app_with_notifications_off() -> Application {
    app::testing::configure_with(app::panel().dashboard(app::admin::fleet()).notifications(false))
        .with_envs(REVERB)
        .create()
}

fn app_polling_every_thirty_seconds() -> Application {
    app::testing::configure_with(
        app::panel()
            .dashboard(app::admin::fleet())
            .notification_polling(Duration::from_secs(30)),
    )
    .create()
}

fn app_polling_every_half_second() -> Application {
    app::testing::configure_with(
        app::panel()
            .dashboard(app::admin::fleet())
            .notification_polling(Duration::from_millis(500)),
    )
    .create()
}

fn app_with_one_team() -> Application {
    app::testing::configure_with(
        app::panel()
            .dashboard(app::admin::fleet())
            .teams(|_user: User| async { Ok(vec![panel::Team::new("1", "Acme Rentals")]) }),
    )
    .create()
}

async fn send_many(user: &User, count: usize) -> laravel::Result<()> {
    for index in 1..=count {
        panel::notify(
            user,
            Message {
                text: format!("Notice {index}"),
                ..Message::default()
            },
        )
        .await?;
    }

    Ok(())
}

async fn list(app: &Application, user: &User) -> Value {
    let response = app.get("/admin/notifications").acting_as(user).await;
    assert_eq!(response.status(), 200, "{}", response.text());

    response.json()
}

async fn shared_notifications(app: &Application, user: Option<&User>, path: &str) -> Value {
    let request = app
        .get(path)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version());
    let response = match user {
        Some(user) => request.acting_as(user).await,
        None => request.await,
    };
    assert_eq!(response.status(), 200, "{path}: {}", response.text());
    let page: Value = response.json();
    assert!(
        page["props"].get("notifications").is_some(),
        "no notifications prop in {}",
        page["props"]
    );

    page["props"]["notifications"].clone()
}

async fn authorize_channel(app: &Application, user: &User, channel: &str) -> u16 {
    app.post("/admin/broadcasting/auth")
        .form([("socket_id", "1234.5678"), ("channel_name", channel)])
        .acting_as(user)
        .await
        .status()
        .as_u16()
}

fn ids(list: &Value) -> Vec<String> {
    list["notifications"]
        .as_array()
        .expect("a notifications array")
        .iter()
        .map(|item| item["id"].as_str().expect("a string id").to_owned())
        .collect()
}

#[laravel::test]
async fn the_notifications_prop_counts_unread(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    send_many(&admin, 2).await?;

    let first = ids(&list(&app, &admin).await)[0].clone();
    let response = app
        .post(&format!("/admin/notifications/{first}/read"))
        .acting_as(&admin)
        .await;
    response.assert_ok();
    assert_eq!(response.json(), json!({ "unread": 1 }));

    assert_eq!(
        shared_notifications(&app, Some(&admin), "/admin").await,
        json!({
            "url": "/admin/notifications",
            "channel": format!("panel.notifications.{}", admin.id),
            "unread": 1,
            "poll_seconds": 15,
        })
    );
    Ok(())
}

#[laravel::test]
async fn the_notifications_prop_is_null_for_guests(app: Application) -> laravel::Result<()> {
    assert_eq!(shared_notifications(&app, None, "/admin/login").await, Value::Null);
    Ok(())
}

#[laravel::test]
async fn the_list_is_newest_first_and_caps_at_fifty(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    send_many(&admin, 51).await?;

    let list = list(&app, &admin).await;

    assert_eq!(list["notifications"].as_array().map(Vec::len), Some(50));
    assert_eq!(list["unread"], json!(51));
    let first = &list["notifications"][0];
    assert_eq!(first["message"], json!("Notice 51"), "{first}");
    assert_eq!(first["read"], json!(false));
    assert_eq!(first["type"], json!("info"));
    assert_eq!(first["icon"], json!("bell"));
    assert_eq!(first["action"], Value::Null);
    assert_eq!(first["team"], Value::Null);
    let created = first["created_at"].as_str().expect("a created_at string");
    assert_eq!(created.len(), "2006-01-02T15:04:05Z".len(), "{created}");
    assert!(created.ends_with('Z'), "{created}");
    Ok(())
}

#[laravel::test]
async fn an_action_comes_back_with_the_notification(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    panel::notify(
        &admin,
        Message {
            text: "Done".into(),
            action: Some(NotificationAction {
                label: "Open".into(),
                url: "/admin".into(),
                new_tab: true,
            }),
            ..Message::default()
        },
    )
    .await?;

    let list = list(&app, &admin).await;

    assert_eq!(
        list["notifications"][0]["action"],
        json!({ "label": "Open", "url": "/admin", "new_tab": true })
    );
    Ok(())
}

#[laravel::test]
async fn another_users_notification_is_404(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let coordinator = user("coordinator@acme.test").await?;
    send_many(&coordinator, 1).await?;
    let id = stored().await?[0].id.clone();

    app.post(&format!("/admin/notifications/{id}/read"))
        .acting_as(&admin)
        .await
        .assert_not_found();
    app.delete(&format!("/admin/notifications/{id}"))
        .acting_as(&admin)
        .await
        .assert_not_found();
    app.post("/admin/notifications/missing/read")
        .acting_as(&admin)
        .await
        .assert_not_found();

    let rows = stored().await?;
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].read_at.is_none(), "the coordinator's row was marked read");
    Ok(())
}

#[laravel::test]
async fn mark_all_and_clear_reach_every_row(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let coordinator = user("coordinator@acme.test").await?;
    send_many(&admin, 51).await?;
    send_many(&coordinator, 2).await?;

    let response = app.post("/admin/notifications/read").acting_as(&admin).await;
    response.assert_ok();
    assert_eq!(response.json(), json!({ "unread": 0 }));
    for row in stored().await? {
        if row.user_id == admin.id.to_string() {
            assert!(row.read_at.is_some(), "row {} is still unread", row.id);
        }
        if row.user_id == coordinator.id.to_string() {
            assert!(
                row.read_at.is_none(),
                "the coordinator's row {} was marked read",
                row.id
            );
        }
    }

    let response = app.delete("/admin/notifications").acting_as(&admin).await;
    response.assert_ok();
    assert_eq!(response.json(), json!({ "unread": 0 }));
    let rows = stored().await?;
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(
        rows.iter().all(|row| row.user_id == coordinator.id.to_string()),
        "{rows:?}"
    );
    Ok(())
}

#[laravel::test]
async fn deleting_one_notification_returns_the_unread_count(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    send_many(&admin, 2).await?;
    let id = stored().await?[0].id.clone();

    let response = app
        .delete(&format!("/admin/notifications/{id}"))
        .acting_as(&admin)
        .await;

    response.assert_ok();
    assert_eq!(response.json(), json!({ "unread": 1 }));
    Ok(())
}

#[laravel::test]
async fn re_marking_a_read_notification_is_ok(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    send_many(&admin, 1).await?;
    let id = stored().await?[0].id.clone();

    for _ in 0..2 {
        let response = app
            .post(&format!("/admin/notifications/{id}/read"))
            .acting_as(&admin)
            .await;
        response.assert_ok();
        assert_eq!(response.json(), json!({ "unread": 0 }));
    }
    Ok(())
}

#[laravel::test(app = app_with_one_team)]
async fn the_team_label_is_resolved_at_read_time(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    for team in ["1", "99"] {
        panel::notify(
            &admin,
            Message {
                text: format!("Team {team}"),
                team: Some(team.into()),
                ..Message::default()
            },
        )
        .await?;
    }

    let list = list(&app, &admin).await;
    let by_message = |message: &str| {
        list["notifications"]
            .as_array()
            .and_then(|items| items.iter().find(|item| item["message"] == json!(message)))
            .cloned()
            .unwrap_or(Value::Null)
    };

    assert_eq!(
        by_message("Team 1")["team"],
        json!({ "id": "1", "label": "Acme Rentals" })
    );
    assert_eq!(by_message("Team 99")["team"], Value::Null);
    assert!(by_message("Team 99").is_object());
    Ok(())
}

#[laravel::test(app = app_with_notifications_off)]
async fn notifications_off_hides_everything(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    assert_eq!(shared_notifications(&app, Some(&admin), "/admin").await, Value::Null);
    app.get("/admin/notifications")
        .acting_as(&admin)
        .await
        .assert_not_found();
    app.post("/admin/notifications/read")
        .acting_as(&admin)
        .await
        .assert_status(404);
    assert_eq!(
        authorize_channel(&app, &admin, &format!("private-panel.notifications.{}", admin.id)).await,
        403
    );
    Ok(())
}

#[laravel::test(app = live_app)]
async fn only_the_owner_may_join_their_channel(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let coordinator = user("coordinator@acme.test").await?;

    assert_eq!(
        authorize_channel(&app, &admin, &format!("private-panel.notifications.{}", admin.id)).await,
        200
    );
    assert_eq!(
        authorize_channel(&app, &admin, &format!("private-panel.notifications.{}", coordinator.id)).await,
        403
    );
    Ok(())
}

#[laravel::test(app = app_polling_every_thirty_seconds)]
async fn polling_interval_is_configurable(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    assert_eq!(
        shared_notifications(&app, Some(&admin), "/admin").await,
        json!({
            "url": "/admin/notifications",
            "channel": format!("panel.notifications.{}", admin.id),
            "unread": 0,
            "poll_seconds": 30,
        })
    );
    Ok(())
}

#[laravel::test]
async fn the_list_order_is_stable_and_sorted_by_time_then_id(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    send_many(&admin, 20).await?;

    let mut rows = stored().await?;
    rows.sort_by(|a, b| b.created_at.cmp(&a.created_at).then_with(|| b.id.cmp(&a.id)));
    let want: Vec<String> = rows.into_iter().map(|row| row.id).collect();
    for _ in 0..2 {
        assert_eq!(ids(&list(&app, &admin).await), want);
    }
    Ok(())
}

#[laravel::test(app = app_polling_every_half_second)]
async fn polling_below_a_second_is_raised_to_one(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    assert_eq!(
        shared_notifications(&app, Some(&admin), "/admin").await,
        json!({
            "url": "/admin/notifications",
            "channel": format!("panel.notifications.{}", admin.id),
            "unread": 0,
            "poll_seconds": 1,
        })
    );
    Ok(())
}
