use laravel::testing::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::{Map, json};

use app::admin::VehiclesResource;
use app::models::{User, Vehicle};
use app::seeders;
use panel::Resource;

const ACME_VEHICLE: u64 = 1;
const GLOBEX_VEHICLE: u64 = 6;

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

fn values(value: serde_json::Value) -> Map<String, serde_json::Value> {
    value.as_object().cloned().expect("an object of attribute values")
}

#[laravel::test]
async fn generic_read_returns_declared_fields_only(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    panel::set_team("0");
    let super_admin = user("admin@fleet.test").await?;

    let read = panel::read::<VehiclesResource>(&super_admin, ACME_VEHICLE).await?;

    assert_eq!(read["year"], 2026);
    assert_eq!(read["make"], "Mercedes-Benz");
    assert_eq!(read["model"], "S-Class");
    assert_eq!(read["vin"], "WDDUG8FB1LA000001");
    assert_eq!(read["license_plate"], "FLT-0001");
    assert!(
        read.get("unavailabilities").is_none(),
        "Read returns only the vehicle's own columns"
    );
    assert_eq!(
        read.as_object().map(|object| object.len()),
        Some(VehiclesResource::fields().len() - 5)
    );
    Ok(())
}

#[laravel::test]
async fn generic_update_writes_declared_fields(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    panel::set_team("0");
    let super_admin = user("admin@fleet.test").await?;

    panel::update::<VehiclesResource>(
        &super_admin,
        ACME_VEHICLE,
        values(json!({ "license_plate": "NEW-0001", "mileage": 999 })),
    )
    .await?;

    let read = panel::read::<VehiclesResource>(&super_admin, ACME_VEHICLE).await?;
    assert_eq!(read["license_plate"], "NEW-0001");
    assert_eq!(read["mileage"], 999);
    Ok(())
}

#[laravel::test]
async fn update_ignores_undeclared_attributes(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    panel::set_team("0");
    let super_admin = user("admin@fleet.test").await?;

    let error = panel::update::<VehiclesResource>(&super_admin, ACME_VEHICLE, values(json!({ "status": "out" })))
        .await
        .expect_err("an undeclared attribute is rejected");
    let invalid = error.downcast_ref::<InvalidInput>().expect("a validation error");
    assert!(
        invalid.errors().contains_key("status"),
        "errors {:?} have nothing on status",
        invalid.errors()
    );

    assert_eq!(Vehicle::find_or_fail(ACME_VEHICLE).await?.status, "available");
    Ok(())
}

#[laravel::test]
async fn explicit_user_no_session(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    panel::set_team("0");
    let super_admin = user("admin@fleet.test").await?;
    let coordinator = user("coordinator@acme.test").await?;

    panel::set_team("1");
    let denied = panel::read::<VehiclesResource>(&coordinator, GLOBEX_VEHICLE)
        .await
        .expect_err("the Acme coordinator can't read a Globex vehicle");
    assert!(
        matches!(denied.status().as_u16(), 403 | 404),
        "coordinator reading a Globex vehicle got {denied:?}, want a 403 or 404"
    );

    panel::read::<VehiclesResource>(&coordinator, ACME_VEHICLE).await?;
    panel::set_team("0");
    panel::read::<VehiclesResource>(&super_admin, GLOBEX_VEHICLE).await?;
    Ok(())
}

#[laravel::test]
async fn update_rejects_values_of_the_wrong_type(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    panel::set_team("0");
    let super_admin = user("admin@fleet.test").await?;

    for (attribute, value) in [("mileage", json!("lots")), ("license_plate", serde_json::Value::Null)] {
        let mut attempt = Map::new();
        attempt.insert(attribute.to_owned(), value);
        let error = panel::update::<VehiclesResource>(&super_admin, ACME_VEHICLE, attempt)
            .await
            .expect_err("a value of the wrong type is rejected");
        let invalid = error.downcast_ref::<InvalidInput>().expect("a validation error");
        assert!(
            invalid.errors().contains_key(attribute),
            "errors {:?} have nothing on {attribute}",
            invalid.errors()
        );
    }

    let vehicle = Vehicle::find_or_fail(ACME_VEHICLE).await?;
    assert_eq!((vehicle.mileage, vehicle.license_plate.as_str()), (8250, "FLT-0001"));
    Ok(())
}
