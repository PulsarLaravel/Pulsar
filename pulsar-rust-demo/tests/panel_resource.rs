use laravel::testing::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::{Map, json};

use app::admin::CarsResource;
use app::models::{Car, User};
use app::policies::CarPolicy;
use app::seeders;
use panel::Resource;

const ACME_CAR: u64 = 1;
const GLOBEX_CAR: u64 = 6;

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

fn values(value: serde_json::Value) -> Map<String, serde_json::Value> {
    value.as_object().cloned().expect("an object of attribute values")
}

#[laravel::test]
async fn generic_read_returns_declared_fields_only(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let super_admin = user("admin@fleet.test").await?;

    let read = panel::read::<CarsResource>(&super_admin, ACME_CAR).await?;

    assert_eq!(read["year"], 2026);
    assert_eq!(read["make"], "Mercedes-Benz");
    assert_eq!(read["model"], "S-Class");
    assert_eq!(read["vin"], "WDDUG8FB1LA000001");
    assert_eq!(read["license_plate"], "FLT-0001");
    assert!(
        read.get("unavailabilities").is_none(),
        "Read returns only the car's own columns"
    );
    assert_eq!(
        read.as_object().map(|object| object.len()),
        Some(CarsResource::fields().len() - 1)
    );
    Ok(())
}

#[laravel::test]
async fn generic_update_writes_declared_fields(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let super_admin = user("admin@fleet.test").await?;

    panel::update::<CarsResource>(
        &super_admin,
        ACME_CAR,
        values(json!({ "license_plate": "NEW-0001", "mileage": 999 })),
    )
    .await?;

    let read = panel::read::<CarsResource>(&super_admin, ACME_CAR).await?;
    assert_eq!(read["license_plate"], "NEW-0001");
    assert_eq!(read["mileage"], 999);
    Ok(())
}

#[laravel::test]
async fn update_ignores_undeclared_attributes(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let super_admin = user("admin@fleet.test").await?;

    let error = panel::update::<CarsResource>(&super_admin, ACME_CAR, values(json!({ "status": "out" })))
        .await
        .expect_err("an undeclared attribute is rejected");
    let invalid = error.downcast_ref::<InvalidInput>().expect("a validation error");
    assert!(
        invalid.errors().contains_key("status"),
        "errors {:?} have nothing on status",
        invalid.errors()
    );

    assert_eq!(Car::find_or_fail(ACME_CAR).await?.status, "available");
    Ok(())
}

#[laravel::test]
async fn explicit_user_no_session(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let super_admin = user("admin@fleet.test").await?;
    let coordinator = user("coordinator@acme.test").await?;

    let denied = panel::read::<CarsResource>(&coordinator, GLOBEX_CAR)
        .await
        .expect_err("the Acme coordinator can't read a Globex car");
    assert!(
        matches!(denied.status().as_u16(), 403 | 404),
        "coordinator reading a Globex car got {denied:?}, want a 403 or 404"
    );

    panel::read::<CarsResource>(&super_admin, GLOBEX_CAR).await?;
    panel::read::<CarsResource>(&coordinator, ACME_CAR).await?;
    Ok(())
}

#[laravel::test]
async fn before_hook_applies_with_explicit_user(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let super_admin = user("admin@fleet.test").await?;
    let globex_car = Car::find_or_fail(GLOBEX_CAR).await?;

    assert!(
        !CarPolicy::manages(&super_admin, &globex_car).await?,
        "the ability itself must refuse the super-admin, so only before can let them through"
    );
    panel::read::<CarsResource>(&super_admin, GLOBEX_CAR).await?;
    Ok(())
}

#[laravel::test]
async fn update_rejects_values_of_the_wrong_type(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let super_admin = user("admin@fleet.test").await?;

    for (attribute, value) in [("mileage", json!("lots")), ("license_plate", serde_json::Value::Null)] {
        let mut attempt = Map::new();
        attempt.insert(attribute.to_owned(), value);
        let error = panel::update::<CarsResource>(&super_admin, ACME_CAR, attempt)
            .await
            .expect_err("a value of the wrong type is rejected");
        let invalid = error.downcast_ref::<InvalidInput>().expect("a validation error");
        assert!(
            invalid.errors().contains_key(attribute),
            "errors {:?} have nothing on {attribute}",
            invalid.errors()
        );
    }

    let car = Car::find_or_fail(ACME_CAR).await?;
    assert_eq!((car.mileage, car.license_plate.as_str()), (8250, "FLT-0001"));
    Ok(())
}
