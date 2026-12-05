use laravel::testing::prelude::*;
use serde_json::{Value, json};

use app::models::{Reservation, User};
use app::seeders;

const ASSIGN_DRIVER: &str = "/admin/resources/reservations/actions/assign-driver";

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

async fn page_in_team(app: &Application, user: &User, path: &str, team: &str) -> Value {
    let response = app
        .get(path)
        .acting_as(user)
        .with_session(json!({ "panel": { "team": team } }))
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;
    assert_eq!(response.status(), 200, "{path} is not OK");

    serde_json::from_str(&response.text()).expect("a page object")
}

async fn page_at(app: &Application, user: &User, path: &str) -> Value {
    page_in_team(app, user, path, "0").await
}

async fn toast_after(app: &Application, user: &User, from: &str, path: &str, body: Value) -> String {
    let response = app.post(path).acting_as(user).from(from).json(body).await;
    assert_eq!(response.status(), 302, "{path} didn't redirect: {}", response.text());

    let page = app
        .get(from)
        .acting_as(user)
        .with_cookies_from(&response)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;
    let payload: Value = serde_json::from_str(&page.text()).expect("a page object");
    let toast = payload["flash"]["toast"]
        .as_str()
        .or_else(|| payload["props"]["flash"]["toast"].as_str());

    toast.unwrap_or_default().to_owned()
}

async fn refused(app: &Application, user: &User, team: &str, body: Value) -> Value {
    let response = app
        .post(ASSIGN_DRIVER)
        .acting_as(user)
        .with_session(json!({ "panel": { "team": team } }))
        .json(body)
        .await;
    assert_eq!(response.status(), 422, "{}", response.text());
    let payload: Value = serde_json::from_str(&response.text()).expect("an error body");

    payload["errors"]["driver_id"].clone()
}

async fn driver_of(id: u64) -> laravel::Result<Option<u64>> {
    Ok(Reservation::find_or_fail(id).await?.driver_id)
}

fn runnable(page: &Value) -> Vec<String> {
    page["props"]["record"]["can"]["actions"]
        .as_array()
        .expect("a list")
        .iter()
        .filter_map(|key| key.as_str().map(str::to_owned))
        .collect()
}

#[laravel::test]
async fn assigning_a_free_driver_at_the_location(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let toast = toast_after(
        &app,
        &admin,
        "/admin/resources/reservations/20",
        ASSIGN_DRIVER,
        json!({ "ids": [20], "driver_id": "3" }),
    )
    .await;

    assert_eq!(toast, "Assign driver: done.");
    assert_eq!(driver_of(20).await?, Some(3));
    Ok(())
}

#[laravel::test]
async fn a_driver_from_another_location_is_refused(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let errors = refused(&app, &admin, "0", json!({ "ids": [20], "driver_id": "1" })).await;

    assert_eq!(errors, json!(["That driver is based at another location."]));
    assert_eq!(driver_of(20).await?, None);
    Ok(())
}

#[laravel::test]
async fn a_busy_driver_is_refused(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let errors = refused(&app, &admin, "0", json!({ "ids": [13], "driver_id": "2" })).await;

    assert_eq!(errors, json!(["That driver is not available for those dates."]));
    assert_eq!(driver_of(13).await?, Some(1));
    Ok(())
}

#[laravel::test]
async fn reassigning_the_same_driver_ignores_its_own_reservation(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let toast = toast_after(
        &app,
        &admin,
        "/admin/resources/reservations/13",
        ASSIGN_DRIVER,
        json!({ "ids": [13], "driver_id": "1" }),
    )
    .await;

    assert_eq!(toast, "Assign driver: done.");
    Ok(())
}

#[laravel::test]
async fn driver_actions_only_run_on_pending_reservations(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let active = runnable(&page_at(&app, &admin, "/admin/resources/reservations/9").await);
    let without_driver = runnable(&page_at(&app, &admin, "/admin/resources/reservations/20").await);
    app.post(ASSIGN_DRIVER)
        .acting_as(&admin)
        .json(json!({ "ids": [9], "driver_id": "1" }))
        .await;

    assert!(!active.iter().any(|key| key.ends_with("-driver")), "{active:?}");
    assert!(
        without_driver.contains(&"assign-driver".to_owned()),
        "{without_driver:?}"
    );
    assert!(
        !without_driver.contains(&"remove-driver".to_owned()),
        "{without_driver:?}"
    );
    assert_eq!(driver_of(9).await?, Some(2));
    Ok(())
}

#[laravel::test]
async fn driver_options_follow_the_team(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let page = page_in_team(&app, &admin, "/admin/resources/reservations/20", "1").await;
    let errors = refused(&app, &admin, "1", json!({ "ids": [20], "driver_id": "4" })).await;

    let assign = page["props"]["actions"]
        .as_array()
        .expect("actions")
        .iter()
        .find(|action| action["key"] == "assign-driver")
        .cloned()
        .expect("assign-driver");
    let options: Vec<String> = assign["fields"][0]["options"]
        .as_array()
        .expect("options")
        .iter()
        .map(|option| {
            format!(
                "{}@{}",
                option["value"].as_str().unwrap_or_default(),
                option["group"].as_str().unwrap_or_default()
            )
        })
        .collect();
    assert_eq!(
        options,
        ["3@Acme JFK Garage", "1@Acme O'Hare Garage", "2@Acme O'Hare Garage"]
    );
    assert_eq!(errors, json!(["The selected driver is invalid."]));
    Ok(())
}

#[laravel::test]
async fn removing_the_driver(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let toast = toast_after(
        &app,
        &admin,
        "/admin/resources/reservations/13",
        "/admin/resources/reservations/actions/remove-driver",
        json!({ "ids": [13] }),
    )
    .await;

    assert_eq!(toast, "Remove driver: done.");
    assert_eq!(driver_of(13).await?, None);
    Ok(())
}

#[laravel::test]
async fn the_reservation_page_shows_executive_driver_and_arrival(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let detail = page_at(&app, &admin, "/admin/resources/reservations/13").await;
    let unassigned = page_at(&app, &admin, "/admin/resources/reservations/20").await;

    let values = &detail["props"]["record"]["values"];
    assert_eq!(values["user_id"]["id"], json!(4));
    assert_eq!(values["driver_id"]["title"], json!("Marcus Bell"));
    assert!(values.as_object().expect("values").contains_key("arrival_at"));
    assert_eq!(unassigned["props"]["record"]["values"]["driver_id"], Value::Null);
    Ok(())
}
