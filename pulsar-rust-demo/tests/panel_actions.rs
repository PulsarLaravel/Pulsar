use laravel::auth::Access;
use laravel::broadcast;
use laravel::db::Builder;
use laravel::testing::prelude::*;
use panel::{Action, ActionInput, ErasedResource, Field, Resource};
use serde_json::{Value, json};

use app::models::{Location, Reservation, Unavailability, User, Vehicle};
use app::seeders;

const RESERVATION_PAGE: &str = "/admin/resources/reservations/13";

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

async fn page_at(app: &Application, user: &User, path: &str) -> Value {
    let response = app
        .get(path)
        .acting_as(user)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;
    assert_eq!(response.status(), 200, "{path} is not OK");

    serde_json::from_str(&response.text()).expect("a page object")
}

async fn toast_after(app: &Application, user: &User, from: &str, path: &str, body: Value) -> String {
    let response = app.post(path).acting_as(user).from(from).json(body).await;
    assert_eq!(response.status(), 302, "{path} didn't redirect: {}", response.text());
    let location = response.header("location").unwrap_or_default();
    assert!(location.ends_with(from), "redirected to {location}, not back to {from}");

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

async fn status_of(id: u64) -> laravel::Result<String> {
    Ok(Reservation::find_or_fail(id).await?.status)
}

fn keys(list: &Value) -> Vec<&str> {
    list.as_array()
        .expect("a list")
        .iter()
        .filter_map(|item| item.get("key").and_then(Value::as_str).or_else(|| item.as_str()))
        .collect()
}

#[laravel::test]
async fn detail_lists_runnable_actions(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let page = page_at(&app, &admin, RESERVATION_PAGE).await;

    let props = &page["props"];
    assert_eq!(
        keys(&props["actions"]),
        ["check-out", "check-in", "cancel", "assign-driver", "remove-driver"]
    );
    assert_eq!(
        keys(&props["record"]["can"]["actions"]),
        ["check-out", "cancel", "assign-driver", "remove-driver"]
    );
    let check_in: Vec<&str> = props["actions"][1]["fields"]
        .as_array()
        .expect("fields")
        .iter()
        .filter_map(|field| field["attribute"].as_str())
        .collect();
    assert_eq!(check_in, ["odometer", "fuel", "notes", "damage", "damage_photos"]);
    Ok(())
}

#[laravel::test]
async fn check_out_runs_and_toasts(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let toast = toast_after(
        &app,
        &admin,
        RESERVATION_PAGE,
        "/admin/resources/reservations/actions/check-out",
        json!({ "ids": [13], "odometer": 99_999, "fuel": 80, "notes": "Clean" }),
    )
    .await;

    assert_eq!(toast, "Check out: done.");
    assert_eq!(status_of(13).await?, "active");
    Ok(())
}

#[laravel::test]
async fn check_in_below_check_out_reading_shows_the_field_error(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let response = app
        .post("/admin/resources/reservations/actions/check-in")
        .acting_as(&admin)
        .json(json!({ "ids": [9], "odometer": 1, "fuel": 50 }))
        .await;

    response.assert_invalid(&["odometer"]);
    assert_eq!(status_of(9).await?, "active");
    Ok(())
}

#[laravel::test]
async fn action_fields_are_validated(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let path = "/admin/resources/reservations/actions/check-out";

    app.post(path)
        .acting_as(&admin)
        .json(json!({ "ids": [13], "odometer": 99_999, "fuel": "abc" }))
        .await
        .assert_invalid_messages(&[("fuel", "The fuel field must be a whole number.")]);
    app.post(path)
        .acting_as(&admin)
        .json(json!({ "ids": [13], "odometer": 99_999, "fuel": 150 }))
        .await
        .assert_invalid_messages(&[("fuel", "The fuel field must not be greater than 100.")]);
    assert_eq!(status_of(13).await?, "pending");
    Ok(())
}

#[laravel::test]
async fn bulk_cancel_reports_failures(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let toast = toast_after(
        &app,
        &admin,
        "/admin/resources/reservations",
        "/admin/resources/reservations/actions/cancel",
        json!({ "ids": [13, 14, 9] }),
    )
    .await;

    assert_eq!(toast, "Cancel: 2 of 3 done. Reservation #9: not allowed.");
    assert_eq!(status_of(13).await?, "cancelled");
    assert_eq!(status_of(14).await?, "cancelled");
    assert_eq!(status_of(9).await?, "active");
    Ok(())
}

#[laravel::test]
async fn bulk_run_treats_out_of_scope_ids_as_not_found(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = user("coordinator@acme.test").await?;

    let toast = toast_after(
        &app,
        &coordinator,
        "/admin/resources/reservations",
        "/admin/resources/reservations/actions/cancel",
        json!({ "ids": [13, 16] }),
    )
    .await;

    assert_eq!(toast, "Cancel: 1 of 2 done. Reservation #16: not found.");
    assert_eq!(status_of(16).await?, "pending");
    Ok(())
}

#[laravel::test]
async fn non_bulk_action_refuses_several_ids(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.post("/admin/resources/reservations/actions/check-out")
        .acting_as(&admin)
        .json(json!({ "ids": [13, 14], "odometer": 99_999, "fuel": 80 }))
        .await
        .assert_invalid_messages(&[("ids", "Check out runs on one record at a time.")]);
    assert_eq!(status_of(13).await?, "pending");
    assert_eq!(status_of(14).await?, "pending");
    Ok(())
}

#[laravel::test]
async fn action_needs_ids(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let path = "/admin/resources/reservations/actions/cancel";
    let many: Vec<u64> = (1..=101).collect();

    app.post(path)
        .acting_as(&admin)
        .json(json!({}))
        .await
        .assert_invalid_messages(&[("ids", "Select at least one record.")]);
    app.post(path)
        .acting_as(&admin)
        .json(json!({ "ids": many }))
        .await
        .assert_invalid_messages(&[("ids", "Select at most 100 records.")]);
    assert_eq!(status_of(13).await?, "pending");
    Ok(())
}

#[laravel::test]
async fn unknown_action_is_not_found(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let response = app
        .post("/admin/resources/reservations/actions/explode")
        .acting_as(&admin)
        .json(json!({ "ids": [13] }))
        .await;

    assert_eq!(response.status(), 404);
    Ok(())
}

#[laravel::test]
async fn take_out_of_rotation_creates_unavailabilities(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let path = "/admin/resources/vehicles/actions/take-out-of-rotation";

    app.post(path)
        .acting_as(&admin)
        .json(json!({ "ids": [1], "from": "2027-01-10", "until": "2027-01-05", "reason": "cleaning" }))
        .await
        .assert_invalid_messages(&[("until", "The until date must be on or after the from date.")]);
    let toast = toast_after(
        &app,
        &admin,
        "/admin/resources/vehicles",
        path,
        json!({ "ids": [1, 3], "from": "2027-01-05", "until": "2027-01-06", "reason": "maintenance" }),
    )
    .await;

    assert_eq!(toast, "Take out of rotation: 2 done.");
    let created = Unavailability::query()
        .filter(Unavailability::reason.eq("maintenance"))
        .get()
        .await?
        .into_iter()
        .filter(|unavailability| {
            [1, 3].contains(&unavailability.unavailable_id)
                && unavailability.starts_at.to_string().starts_with("2027-01-05")
        })
        .count();
    assert_eq!(created, 2);

    let response = app.get("/admin/notifications").acting_as(&admin).await;
    assert_eq!(response.status(), 200, "{}", response.text());
    let list: Value = response.json();
    assert_eq!(list["unread"], 2);
    let first = &list["notifications"][0];
    assert!(
        first["message"]
            .as_str()
            .unwrap_or_default()
            .ends_with("is out of rotation"),
        "{first}"
    );
    assert_eq!(first["type"], "warning");
    assert_eq!(first["icon"], "wrench");
    let id = first["action"]["url"]
        .as_str()
        .unwrap_or_default()
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_owned();
    assert!(["1", "3"].contains(&id.as_str()), "{first}");
    assert_eq!(first["action"]["url"], format!("/admin/resources/vehicles/{id}"));
    let vehicle = Vehicle::find_or_fail(id.parse::<u64>().unwrap()).await?;
    let location = Location::find_or_fail(vehicle.location_id).await?;
    assert_eq!(first["team"]["id"], location.company_id.to_string());
    Ok(())
}

async fn nothing(_user: User, _vehicle: Vehicle, _input: ActionInput) -> laravel::Result<()> {
    Ok(())
}

macro_rules! vehicles_with_actions {
    ($name:ident, $actions:expr) => {
        struct $name;

        impl Resource for $name {
            type Model = Vehicle;
            type User = User;

            const KEY: &'static str = "vehicles";
            const LABEL: &'static str = "Vehicles";
            const NAME: &'static str = "Vehicle";

            fn fields() -> Vec<Field<Vehicle, User>> {
                vec![Field::text("Make", Vehicle::make)]
            }

            fn actions() -> Vec<Action<Vehicle, User>> {
                $actions
            }

            fn query() -> Builder<Vehicle> {
                Vehicle::query()
            }

            fn record_id(vehicle: &Vehicle) -> u64 {
                vehicle.id
            }

            async fn view_any(_user: &User) -> laravel::Result<Access> {
                Ok(Access::allow())
            }

            async fn create(_user: &User) -> laravel::Result<Access> {
                Ok(Access::allow())
            }

            async fn view(_user: &User, _vehicle: &Vehicle) -> laravel::Result<Access> {
                Ok(Access::allow())
            }

            async fn update(_user: &User, _vehicle: &Vehicle) -> laravel::Result<Access> {
                Ok(Access::allow())
            }

            async fn delete(_user: &User, _vehicle: &Vehicle) -> laravel::Result<Access> {
                Ok(Access::allow())
            }
        }
    };
}

vehicles_with_actions!(BadActionKey, vec![Action::new("Close It", "Close", nothing)]);
vehicles_with_actions!(
    TwoActions,
    vec![
        Action::new("close", "Close", nothing),
        Action::new("close", "Close again", nothing)
    ]
);
vehicles_with_actions!(
    BadgeAction,
    vec![Action::new("close", "Close", nothing).fields(vec![Field::badge("Status", Vehicle::status)])]
);
vehicles_with_actions!(
    StrayMediaAction,
    vec![Action::new("close", "Close", nothing).fields(vec![panel::media::images("Scans", "scans")])]
);
vehicles_with_actions!(
    BulkMediaAction,
    vec![
        Action::new("close", "Close", nothing)
            .bulk()
            .fields(vec![panel::media::images("Photos", "photos")])
    ]
);
vehicles_with_actions!(
    IdsAction,
    vec![Action::new("close", "Close", nothing).fields(vec![Field::text_input("Ids", "ids")])]
);

#[test]
fn action_key_must_be_url_safe() {
    let error = panel::Erased::<BadActionKey>::default().validate().unwrap_err();

    assert_eq!(
        error,
        r#"panel: action key "Close It" on "vehicles" must start with a lowercase letter and use only lowercase letters, digits and dashes"#
    );
}

#[test]
fn duplicate_action_keys_fail_boot() {
    let error = panel::Erased::<TwoActions>::default().validate().unwrap_err();

    assert_eq!(error, r#"panel: two actions on "vehicles" use the key "close""#);
}

#[test]
fn action_fields_use_form_components() {
    let error = panel::Erased::<BadgeAction>::default().validate().unwrap_err();

    assert_eq!(
        error,
        r#"panel: action "close" on "vehicles" can't ask for "status": only text, number, select, date and media fields can"#
    );
}

#[test]
fn action_fields_cant_be_named_ids() {
    let error = panel::Erased::<IdsAction>::default().validate().unwrap_err();

    assert_eq!(error, r#"panel: action "close" on "vehicles" can't name a field "ids""#);
}

#[test]
fn action_media_fields_must_be_resource_media_fields() {
    let error = panel::Erased::<StrayMediaAction>::default().validate().unwrap_err();

    assert_eq!(
        error,
        r#"panel: action "close" on "vehicles" has media field "scans" that isn't a media field of the resource"#
    );
}

#[test]
fn bulk_actions_cant_have_media_fields() {
    let error = panel::Erased::<BulkMediaAction>::default().validate().unwrap_err();

    assert_eq!(
        error,
        r#"panel: bulk action "close" on "vehicles" can't have media field "photos""#
    );
}
