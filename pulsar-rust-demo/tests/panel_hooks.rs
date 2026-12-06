use std::sync::{LazyLock, Mutex};

use laravel::event::Event;
use laravel::model::{Created, Deleted, Updated};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use app::models::{Reservation, User, Vehicle};
use app::seeders;

const ACME_LOCATION: u64 = 1;

static RAN: LazyLock<Mutex<Vec<String>>> = LazyLock::new(|| Mutex::new(Vec::new()));

static EVENTS: LazyLock<Mutex<Vec<String>>> = LazyLock::new(|| Mutex::new(Vec::new()));

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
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

fn recording_actions() -> Application {
    app::testing::configure_with(app::panel().action_ran(
        |_user: User, resource: &'static str, action: &'static str, id: u64| async move {
            RAN.lock()
                .expect("the record lock")
                .push(format!("{resource} {action} {id} {}", panel::in_panel()));
            Ok(())
        },
    ))
    .create()
}

fn failing_actions() -> Application {
    app::testing::configure_with(app::panel().action_ran(
        |_user: User, _resource: &'static str, _action: &'static str, _id: u64| async move {
            Err(laravel::Error::msg("audit store down"))
        },
    ))
    .create()
}

fn listening_to_vehicles() -> Application {
    app::testing::configure_with(app::panel())
        .with_events(|events, _| {
            events.listen_at_dispatch(async |event: Event<Created<Vehicle>>| -> laravel::Result<()> {
                EVENTS
                    .lock()
                    .expect("the event lock")
                    .push(format!("created {}", event.model.id));
                Ok(())
            });
            events.listen_at_dispatch(async |event: Event<Updated<Vehicle>>| -> laravel::Result<()> {
                let columns: Vec<&str> = event.changes.columns().collect();
                EVENTS.lock().expect("the event lock").push(format!(
                    "updated {} {}",
                    event.model.id,
                    columns.contains(&"mileage")
                ));
                Ok(())
            });
            events.listen_at_dispatch(async |event: Event<Deleted<Vehicle>>| -> laravel::Result<()> {
                EVENTS
                    .lock()
                    .expect("the event lock")
                    .push(format!("deleted {}", event.model.id));
                Ok(())
            });
        })
        .create()
}

#[laravel::test(app = recording_actions)]
async fn action_ran_sees_each_record_that_ran(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.post("/admin/resources/reservations/actions/cancel")
        .acting_as(&admin)
        .from("/admin/resources/reservations")
        .json(json!({ "ids": [13, 14, 9] }))
        .await
        .assert_redirect();

    assert_eq!(
        *RAN.lock().expect("the record lock"),
        ["reservations cancel 13 true", "reservations cancel 14 true"]
    );
    Ok(())
}

#[laravel::test(app = failing_actions)]
async fn action_ran_error_rolls_the_action_back(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let response = app
        .post("/admin/resources/reservations/actions/cancel")
        .acting_as(&admin)
        .json(json!({ "ids": [13] }))
        .await;

    assert_eq!(response.status(), 500);
    assert_ne!(Reservation::find_or_fail(13_u64).await?.status, "cancelled");
    Ok(())
}

#[laravel::test(app = listening_to_vehicles)]
async fn panel_writes_dispatch_model_events(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.post("/admin/resources/vehicles")
        .acting_as(&admin)
        .json(new_vehicle("VOLVO000000000004", "NEW-0005"))
        .await
        .assert_redirect_to("/admin/resources/vehicles/13");
    app.put("/admin/resources/vehicles/13")
        .acting_as(&admin)
        .json(json!({ "mileage": 99001 }))
        .await
        .assert_redirect_to("/admin/resources/vehicles/13");
    app.delete("/admin/resources/vehicles/13")
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/resources/vehicles");

    assert_eq!(
        *EVENTS.lock().expect("the event lock"),
        ["created 13", "updated 13 true", "deleted 13"]
    );
    Ok(())
}

#[laravel::test(app = app::testing::create)]
async fn in_panel_is_false_outside_a_request(_app: Application) -> laravel::Result<()> {
    assert!(!panel::in_panel());
    assert_eq!(panel::panel_user_id(), None);
    Ok(())
}

#[laravel::test(app = app::testing::create)]
async fn column_helpers_read_declared_columns_only(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let vehicle = Vehicle::find_or_fail(1_u64).await?;

    let values = panel::column_values::<app::admin::VehiclesResource>(&vehicle);
    let labels = panel::column_labels::<app::admin::VehiclesResource>();

    assert_eq!(values["mileage"], json!(8250));
    assert!(!values.contains_key("unavailabilities"));
    assert!(labels.contains(&("mileage", "Mileage")));
    assert_eq!(labels.len(), values.len());
    Ok(())
}
