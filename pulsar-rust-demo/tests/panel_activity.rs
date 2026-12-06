use laravel::testing::prelude::*;
use serde_json::{Value, json};
use spatie_activitylog::Activity;
use spatie_permission::{Registrar, TeamRole};

use app::models::User;
use app::seeders;

const ACME_LOCATION: u64 = 1;

struct Logged {
    description: String,
    event: String,
    subject: String,
    causer: String,
    changes: Value,
    properties: Value,
}

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

async fn activity_log() -> laravel::Result<Vec<Logged>> {
    let rows = Activity::query().order_by(Activity::id).get().await?;

    Ok(rows
        .into_iter()
        .map(|row| Logged {
            description: row.description.clone(),
            event: row.event.clone().unwrap_or_default(),
            subject: format!(
                "{} {}",
                row.subject_type.clone().unwrap_or_default(),
                row.subject_id
                    .as_ref()
                    .map(|id| id.as_str().to_owned())
                    .unwrap_or_default()
            ),
            causer: format!(
                "{} {}",
                row.causer_type.clone().unwrap_or_default(),
                row.causer_id
                    .as_ref()
                    .map(|id| id.as_str().to_owned())
                    .unwrap_or_default()
            ),
            changes: row.attribute_changes.clone(),
            properties: row.properties.clone(),
        })
        .collect())
}

fn new_vehicle(vin: &str, plate: &str) -> Value {
    json!({
        "year": 2024,
        "make": "Volvo",
        "model": "XC90",
        "vin": vin,
        "license_plate": plate,
        "location_id": ACME_LOCATION,
        "color": "#1e3a8a",
        "mileage": 120,
        "fuel_type": "hybrid",
        "seats": 7,
    })
}

async fn page_at(app: &Application, user: &User, path: &str) -> Value {
    let response = app
        .get(path)
        .acting_as(user)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;
    assert_eq!(response.status(), 200, "{path} is not OK: {}", response.text());

    serde_json::from_str(&response.text()).expect("a page object")
}

async fn relation(app: &Application, user: &User, path: &str, name: &str) -> Value {
    let response = app
        .get(path)
        .acting_as(user)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .header("x-inertia-partial-data", format!("relations.{name}"))
        .header("x-inertia-partial-component", "Panel/ResourceDetail")
        .await;
    assert_eq!(response.status(), 200, "{path} for relation {name}");
    let page: Value = serde_json::from_str(&response.text()).expect("a page object");

    page["props"]["relations"][name].clone()
}

fn row_ids(payload: &Value) -> Vec<u64> {
    payload["rows"]
        .as_array()
        .expect("rows are a list")
        .iter()
        .filter_map(|row| row["id"].as_u64())
        .collect()
}

async fn update_mileage(app: &Application, user: &User, vehicle: u64, mileage: u64) {
    app.put(format!("/admin/resources/vehicles/{vehicle}"))
        .acting_as(user)
        .json(json!({ "mileage": mileage }))
        .await
        .assert_redirect_to(format!("/admin/resources/vehicles/{vehicle}"));
}

#[laravel::test]
async fn seeding_leaves_the_activity_log_empty(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    assert!(activity_log().await?.is_empty());
    Ok(())
}

#[laravel::test]
async fn panel_update_logs_the_admin_the_source_and_only_changed_fields(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    update_mileage(&app, &admin, 1, 99001).await;

    let logged = activity_log().await?;
    assert_eq!(logged.len(), 1);
    let entry = &logged[0];
    assert_eq!(entry.event, "updated");
    assert_eq!(entry.subject, "vehicle 1");
    assert_eq!(entry.causer, format!("user {}", admin.id));
    assert_eq!(entry.properties["source"], "ui");
    assert_eq!(
        entry.changes,
        json!({ "attributes": { "mileage": 99001 }, "old": { "mileage": 8250 } })
    );
    Ok(())
}

#[laravel::test]
async fn panel_create_and_delete_are_logged(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.post("/admin/resources/vehicles")
        .acting_as(&admin)
        .json(new_vehicle("VOLVO000000000004", "NEW-0005"))
        .await
        .assert_redirect_to("/admin/resources/vehicles/13");
    app.delete("/admin/resources/vehicles/13")
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/resources/vehicles");

    let events: Vec<String> = activity_log()
        .await?
        .iter()
        .map(|entry| format!("{} {}", entry.event, entry.subject))
        .collect();
    assert_eq!(events, ["created vehicle 13", "deleted vehicle 13"]);
    Ok(())
}

#[laravel::test]
async fn panel_passwords_are_never_logged(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.put("/admin/resources/users/3")
        .acting_as(&admin)
        .json(json!({ "name": "Janet Cooper" }))
        .await
        .assert_redirect_to("/admin/resources/users/3");

    for entry in activity_log().await? {
        for part in ["attributes", "old"] {
            assert!(entry.changes[part].get("password").is_none(), "{}", entry.changes);
        }
    }
    Ok(())
}

#[laravel::test]
async fn bulk_action_logs_a_run_for_each_record_that_ran(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.post("/admin/resources/reservations/actions/cancel")
        .acting_as(&admin)
        .from("/admin/resources/reservations")
        .json(json!({ "ids": [13, 14, 9] }))
        .await
        .assert_redirect();

    let runs: Vec<String> = activity_log()
        .await?
        .iter()
        .filter(|entry| entry.event == "run")
        .map(|entry| format!("{} {} {}", entry.description, entry.subject, entry.properties))
        .collect();
    assert_eq!(
        runs,
        [
            r#"Ran Cancel reservation 13 {"action":"cancel","source":"ui"}"#,
            r#"Ran Cancel reservation 14 {"action":"cancel","source":"ui"}"#,
        ]
    );
    Ok(())
}

#[laravel::test]
async fn a_failed_write_leaves_no_activity(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let registrar = laravel::resolve::<Registrar<TeamRole>>().await?;
    let auditor = registrar.create_role("auditor", "web", Some("1")).await?;
    registrar
        .role(&auditor)
        .await?
        .sync_permissions(["view vehicles", "delete roles"])
        .await?;
    let admin = user("admin@fleet.test").await?;
    let coordinator = user("coordinator@acme.test").await?;

    app.put("/admin/resources/vehicles/1")
        .acting_as(&admin)
        .json(json!({ "mileage": "lots" }))
        .await
        .assert_status(422);
    app.put("/admin/resources/users/3")
        .acting_as(&coordinator)
        .json(json!({ "name": "Janet Cooper", "roles": ["auditor"] }))
        .await
        .assert_status(422);

    assert!(activity_log().await?.is_empty());
    Ok(())
}

#[laravel::test]
async fn coordinator_sees_only_acme_activity(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let coordinator = user("coordinator@acme.test").await?;
    update_mileage(&app, &admin, 1, 99001).await;
    update_mileage(&app, &admin, 6, 99002).await;

    let everything = page_at(&app, &admin, "/admin/resources/activity").await;
    let acme = page_at(&app, &coordinator, "/admin/resources/activity").await;

    assert_eq!(row_ids(&everything["props"]), [2, 1]);
    assert_eq!(row_ids(&acme["props"]), [1]);
    assert_eq!(acme["props"]["rows"][0]["values"]["changes"], "Mileage: 8250 → 99001");
    Ok(())
}

#[laravel::test]
async fn vehicle_detail_shows_its_activity(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    update_mileage(&app, &admin, 1, 99001).await;
    update_mileage(&app, &admin, 2, 99002).await;

    let activity = relation(&app, &admin, "/admin/resources/vehicles/1", "activity").await;

    assert_eq!(row_ids(&activity), [1]);
    Ok(())
}

#[laravel::test]
async fn activity_can_be_filtered_by_event(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    app.post("/admin/resources/vehicles")
        .acting_as(&admin)
        .json(new_vehicle("VOLVO000000000004", "NEW-0005"))
        .await
        .assert_redirect_to("/admin/resources/vehicles/13");
    update_mileage(&app, &admin, 13, 12).await;

    let page = page_at(&app, &admin, "/admin/resources/activity?filter_event=created").await;

    assert_eq!(row_ids(&page["props"]), [1]);
    Ok(())
}

#[laravel::test]
async fn activity_is_read_only(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    update_mileage(&app, &admin, 1, 99001).await;

    app.get("/admin/resources/activity/new")
        .acting_as(&admin)
        .await
        .assert_status(403);
    app.put("/admin/resources/activity/1")
        .acting_as(&admin)
        .json(json!({ "description": "x" }))
        .await
        .assert_status(403);
    app.delete("/admin/resources/activity/1")
        .acting_as(&admin)
        .await
        .assert_status(403);
    Ok(())
}

#[laravel::test]
async fn a_viewer_without_view_activity_is_kept_out(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let viewer = user("robert@acme.test").await?;

    app.get("/admin/resources/activity")
        .acting_as(&viewer)
        .await
        .assert_status(403);
    Ok(())
}

#[laravel::test]
async fn an_update_that_changes_no_logged_field_leaves_no_activity(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.post("/admin/resources/reservations/actions/cancel")
        .acting_as(&admin)
        .from("/admin/resources/reservations")
        .json(json!({ "ids": [13] }))
        .await
        .assert_redirect();

    let events: Vec<String> = activity_log()
        .await?
        .iter()
        .map(|entry| format!("{} {}", entry.event, entry.subject))
        .collect();
    assert_eq!(events, ["updated reservation 13", "run reservation 13"]);
    Ok(())
}

#[laravel::test]
async fn coordinator_cannot_open_another_companys_activity(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let coordinator = user("coordinator@acme.test").await?;
    update_mileage(&app, &admin, 6, 99002).await;

    app.get("/admin/resources/activity/1")
        .acting_as(&coordinator)
        .await
        .assert_status(404);
    Ok(())
}
