use laravel::testing::prelude::*;
use serde_json::{Value, json};

use app::models::{Car, User};
use app::seeders;

const ACME_CAR: u64 = 1;
const GLOBEX_LOCATION: u64 = 4;
const ACME_LOCATION: u64 = 1;

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

fn new_car(vin: &str, plate: &str, location: u64) -> Value {
    json!({
        "year": 2024,
        "make": "Volvo",
        "model": "XC90",
        "vin": vin,
        "license_plate": plate,
        "location_id": location,
        "color": "#1e3a8a",
        "mileage": 120,
        "fuel_type": "hybrid",
        "seats": 7,
    })
}

#[laravel::test]
async fn create_form_renders_the_form(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let response = app
        .get("/admin/resources/cars/new")
        .acting_as(&admin)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;
    response
        .assert_ok()
        .assert_header("x-inertia", "true")
        .assert_json_path("component", "Panel/ResourceForm")
        .assert_json_path("props.mode", "create");
    Ok(())
}

#[laravel::test]
async fn store_creates_a_car(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let before = Car::query().count().await?;

    app.post("/admin/resources/cars")
        .acting_as(&admin)
        .json(new_car("VOLVO000000000001", "NEW-0001", ACME_LOCATION))
        .await
        .assert_redirect();

    assert_eq!(Car::query().count().await?, before + 1);
    Ok(())
}

#[laravel::test]
async fn store_refuses_a_duplicate_vin(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let existing = Car::find_or_fail(ACME_CAR).await?;

    app.post("/admin/resources/cars")
        .acting_as(&admin)
        .json(new_car(&existing.vin, "NEW-0002", ACME_LOCATION))
        .await
        .assert_invalid_messages(&[("vin", "The vin has already been taken.")]);
    Ok(())
}

#[laravel::test]
async fn store_refuses_a_location_from_another_company(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = user("coordinator@acme.test").await?;

    app.post("/admin/resources/cars")
        .acting_as(&coordinator)
        .json(new_car("VOLVO000000000002", "NEW-0003", GLOBEX_LOCATION))
        .await
        .assert_invalid_messages(&[("location_id", "The selected location is invalid.")]);
    Ok(())
}

#[laravel::test]
async fn store_refuses_a_field_that_is_not_on_the_form(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let mut attempt = new_car("VOLVO000000000003", "NEW-0004", ACME_LOCATION);
    attempt["status"] = json!("out");

    app.post("/admin/resources/cars")
        .acting_as(&admin)
        .json(attempt)
        .await
        .assert_invalid(&["status"]);
    Ok(())
}

#[laravel::test]
async fn store_reports_missing_required_fields(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.post("/admin/resources/cars")
        .acting_as(&admin)
        .json(json!({ "year": 1980 }))
        .await
        .assert_invalid_messages(&[
            ("make", "The make field is required."),
            ("year", "The year field must be at least 1990."),
        ]);
    Ok(())
}

#[laravel::test]
async fn edit_keeps_the_cars_own_vin(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let car = Car::find_or_fail(ACME_CAR).await?;

    app.put(format!("/admin/resources/cars/{ACME_CAR}"))
        .acting_as(&admin)
        .json(json!({ "vin": car.vin, "license_plate": "FLT-0001", "mileage": 9000 }))
        .await
        .assert_redirect_to(format!("/admin/resources/cars/{ACME_CAR}"));

    assert_eq!(Car::find_or_fail(ACME_CAR).await?.mileage, 9000);
    Ok(())
}

#[laravel::test]
async fn edit_refuses_a_wrong_type(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.put(format!("/admin/resources/cars/{ACME_CAR}"))
        .acting_as(&admin)
        .json(json!({ "mileage": "lots" }))
        .await
        .assert_invalid_messages(&[("mileage", "The mileage field must be a whole number.")]);
    assert_eq!(Car::find_or_fail(ACME_CAR).await?.mileage, 8250);
    Ok(())
}

#[laravel::test]
async fn car_with_reservations_cannot_be_deleted(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let response = app
        .delete(format!("/admin/resources/cars/{ACME_CAR}"))
        .acting_as(&admin)
        .header("accept", "application/json")
        .await;
    response.assert_status(403);
    assert_eq!(
        response.json()["message"],
        "This car has reservations and can't be deleted."
    );
    assert!(Car::find(ACME_CAR).await?.is_some());
    Ok(())
}

#[laravel::test]
async fn car_without_reservations_can_be_deleted(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.post("/admin/resources/cars")
        .acting_as(&admin)
        .json(new_car("VOLVO000000000004", "NEW-0005", ACME_LOCATION))
        .await
        .assert_redirect();
    let created = Car::query()
        .filter(Car::license_plate.eq("NEW-0005"))
        .first_or_fail()
        .await?;

    app.delete(format!("/admin/resources/cars/{}", created.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/resources/cars");

    assert!(Car::find(created.id).await?.is_none());
    Ok(())
}

#[laravel::test]
async fn coordinator_cannot_open_another_companys_edit_form(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = user("coordinator@acme.test").await?;

    app.get("/admin/resources/cars/6/edit")
        .acting_as(&coordinator)
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn store_uses_the_fields_own_messages(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.post("/admin/resources/cars")
        .acting_as(&admin)
        .json(new_car("VOLVO000000000005", "FLT-0001", ACME_LOCATION))
        .await
        .assert_invalid_messages(&[("license_plate", "That plate is already registered to another car.")]);

    app.post("/admin/resources/cars")
        .acting_as(&admin)
        .json(new_car("VOLVO000000000006", "", ACME_LOCATION))
        .await
        .assert_invalid_messages(&[("license_plate", "Every car needs a license plate.")]);
    Ok(())
}
