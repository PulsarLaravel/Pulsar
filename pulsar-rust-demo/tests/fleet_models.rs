use laravel::model::create;
use laravel::testing::prelude::*;

use app::models::{Company, Driver, Location, Unavailability, Unavailable, Vehicle};

#[laravel::test]
async fn vehicle_belongs_to_location_and_company(_app: Application) -> laravel::Result<()> {
    let company = Company::factory().create().await?;
    let location = Location::factory().for_(Location::company, &company).create().await?;
    let vehicle = Vehicle::factory().for_(Vehicle::location, &location).create().await?;

    let loaded = Vehicle::query()
        .with(Vehicle::location)
        .find_or_fail(vehicle.id)
        .await?;

    assert_eq!(loaded.location.company_id, company.id);
    Ok(())
}

#[laravel::test]
async fn unavailability_morphs_to_vehicle_and_driver(_app: Application) -> laravel::Result<()> {
    let vehicle = Vehicle::factory().create().await?;
    let driver = Driver::factory().create().await?;

    create!(Unavailability::factory() { unavailable: &vehicle, reason: "maintenance" }).await?;
    create!(Unavailability::factory() { unavailable: &driver, reason: "vacation" }).await?;

    let rows = Unavailability::query()
        .with(Unavailability::unavailable)
        .order_by(Unavailability::id.asc())
        .get()
        .await?;

    assert_eq!(rows.len(), 2);

    match &*rows[0].unavailable {
        Unavailable::Vehicle(loaded) => assert_eq!(loaded.id, vehicle.id),
        other => panic!("first row should point at the vehicle, got {other:?}"),
    }
    assert_eq!(rows[0].reason, "maintenance");

    match &*rows[1].unavailable {
        Unavailable::Driver(loaded) => assert_eq!(loaded.id, driver.id),
        other => panic!("second row should point at the driver, got {other:?}"),
    }
    assert_eq!(rows[1].reason, "vacation");
    Ok(())
}

#[laravel::test]
async fn vin_and_plate_unique(_app: Application) -> laravel::Result<()> {
    let first = Vehicle::factory().create().await?;

    let duplicate_vin = create!(Vehicle::factory() {
        location_id: first.location_id,
        vin: first.vin.clone(),
        license_plate: "UNIQUE-1",
    })
    .await;
    assert!(duplicate_vin.is_err(), "a second vehicle with the same VIN was created");

    let duplicate_plate = create!(Vehicle::factory() {
        location_id: first.location_id,
        vin: "UNIQUEVIN00000001",
        license_plate: first.license_plate.clone(),
    })
    .await;
    assert!(
        duplicate_plate.is_err(),
        "a second vehicle with the same plate was created"
    );
    Ok(())
}
