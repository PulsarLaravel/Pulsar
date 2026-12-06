use laravel::db::Json;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::InvalidInput;

use app::fleet::{self, ReservationInput};
use app::models::{Company, Driver, Location, OpeningHours, Reservation, Unavailability, User, Vehicle};

struct Fixture {
    company: Company,
    location: Location,
    vehicle: Vehicle,
    driver: Driver,
    executive: User,
}

async fn fleet_fixture() -> laravel::Result<Fixture> {
    let company = Company::factory().create().await?;
    let location = Location::factory().for_(Location::company, &company).create().await?;
    let vehicle = Vehicle::factory().for_(Vehicle::location, &location).create().await?;
    let driver = Driver::factory().for_(Driver::location, &location).create().await?;
    let executive = User::factory().for_(User::company, &company).create().await?;
    Ok(Fixture {
        company,
        location,
        vehicle,
        driver,
        executive,
    })
}

fn at(value: &str) -> Timestamp {
    value.parse().expect("valid RFC 3339 timestamp")
}

async fn book(fixture: &Fixture, starts: &str, ends: &str, status: &str) -> laravel::Result<Reservation> {
    create!(Reservation::factory() {
        user: &fixture.executive,
        vehicle: &fixture.vehicle,
        starts_at: at(starts),
        ends_at: at(ends),
        status: status,
    })
    .await
}

fn assert_field_error<T: std::fmt::Debug>(result: laravel::Result<T>, field: &str) {
    let error = result.expect_err("expected a validation error");
    let invalid = error
        .downcast_ref::<InvalidInput>()
        .unwrap_or_else(|| panic!("expected a validation error on {field}, got {error:?}"));
    assert!(
        invalid.errors().contains_key(field),
        "validation errors {:?} have nothing on {field}",
        invalid.errors()
    );
}

#[laravel::test]
async fn overlap_blocks(_app: Application) -> laravel::Result<()> {
    let fixture = fleet_fixture().await?;
    book(&fixture, "2026-12-08T09:00:00Z", "2026-12-10T09:00:00Z", "pending").await?;

    let available = fleet::vehicle_available(
        fixture.vehicle.id,
        at("2026-12-09T09:00:00Z"),
        at("2026-12-11T09:00:00Z"),
        0,
    )
    .await?;

    assert!(
        !available,
        "vehicle reported available during an overlapping pending reservation"
    );
    Ok(())
}

#[laravel::test]
async fn back_to_back_is_available(_app: Application) -> laravel::Result<()> {
    let fixture = fleet_fixture().await?;
    book(&fixture, "2026-12-08T09:00:00Z", "2026-12-10T09:00:00Z", "active").await?;

    let available = fleet::vehicle_available(
        fixture.vehicle.id,
        at("2026-12-10T09:00:00Z"),
        at("2026-12-12T09:00:00Z"),
        0,
    )
    .await?;

    assert!(
        available,
        "a booking starting exactly when another ends was rejected; ranges must be half-open"
    );
    Ok(())
}

#[laravel::test]
async fn cancelled_does_not_block(_app: Application) -> laravel::Result<()> {
    for status in ["cancelled", "completed"] {
        let fixture = fleet_fixture().await?;
        book(&fixture, "2026-12-08T09:00:00Z", "2026-12-10T09:00:00Z", status).await?;

        let available = fleet::vehicle_available(
            fixture.vehicle.id,
            at("2026-12-09T09:00:00Z"),
            at("2026-12-11T09:00:00Z"),
            0,
        )
        .await?;

        assert!(available, "a {status} reservation blocked availability");
    }
    Ok(())
}

#[laravel::test]
async fn unavailability_blocks_vehicle_and_driver(_app: Application) -> laravel::Result<()> {
    let fixture = fleet_fixture().await?;
    create!(Unavailability::factory() {
        unavailable: &fixture.vehicle,
        starts_at: at("2026-12-08T00:00:00Z"),
        ends_at: at("2026-12-15T00:00:00Z"),
        reason: "maintenance",
    })
    .await?;
    create!(Unavailability::factory() {
        unavailable: &fixture.driver,
        starts_at: at("2026-12-08T00:00:00Z"),
        ends_at: at("2026-12-15T00:00:00Z"),
        reason: "vacation",
    })
    .await?;
    let (starts, ends) = (at("2026-12-09T09:00:00Z"), at("2026-12-10T09:00:00Z"));

    assert!(
        !fleet::vehicle_available(fixture.vehicle.id, starts, ends, 0).await?,
        "vehicle available during maintenance"
    );
    assert!(
        !fleet::driver_available(fixture.driver.id, starts, ends, 0).await?,
        "driver available during vacation"
    );
    Ok(())
}

#[laravel::test]
async fn cross_company_rejected(_app: Application) -> laravel::Result<()> {
    let fixture = fleet_fixture().await?;
    let other = User::factory().executive().create().await?;

    let result = fleet::validate_reservation(&ReservationInput {
        user_id: other.id,
        vehicle_id: fixture.vehicle.id,
        driver_id: None,
        starts_at: at("2026-12-08T09:00:00Z"),
        ends_at: at("2026-12-10T09:00:00Z"),
    })
    .await;

    assert_field_error(result, "vehicle_id");
    Ok(())
}

#[laravel::test]
async fn driver_other_location_rejected(_app: Application) -> laravel::Result<()> {
    let fixture = fleet_fixture().await?;
    let elsewhere = Location::factory()
        .for_(Location::company, &fixture.company)
        .create()
        .await?;
    let driver = Driver::factory().for_(Driver::location, &elsewhere).create().await?;

    let result = fleet::validate_reservation(&ReservationInput {
        user_id: fixture.executive.id,
        vehicle_id: fixture.vehicle.id,
        driver_id: Some(driver.id),
        starts_at: at("2026-12-08T09:00:00Z"),
        ends_at: at("2026-12-10T09:00:00Z"),
    })
    .await;

    assert_field_error(result, "driver_id");
    Ok(())
}

#[laravel::test]
async fn ends_before_starts_rejected(_app: Application) -> laravel::Result<()> {
    let fixture = fleet_fixture().await?;

    let result = fleet::validate_reservation(&ReservationInput {
        user_id: fixture.executive.id,
        vehicle_id: fixture.vehicle.id,
        driver_id: None,
        starts_at: at("2026-12-10T09:00:00Z"),
        ends_at: at("2026-12-10T09:00:00Z"),
    })
    .await;

    assert_field_error(result, "ends_at");
    Ok(())
}

#[laravel::test]
async fn pickup_outside_opening_hours_rejected(_app: Application) -> laravel::Result<()> {
    let fixture = fleet_fixture().await?;
    let business_hours: OpeningHours = [
        "monday",
        "tuesday",
        "wednesday",
        "thursday",
        "friday",
        "saturday",
        "sunday",
    ]
    .into_iter()
    .map(|day| (day.to_string(), vec!["08:00-20:00".to_string()]))
    .collect();
    let mut location = fixture.location.clone();
    update!(location {
        timezone: "America/Chicago",
        opening_hours: Json(business_hours),
    })
    .await?;

    let after_hours_in_chicago = fleet::validate_reservation(&ReservationInput {
        user_id: fixture.executive.id,
        vehicle_id: fixture.vehicle.id,
        driver_id: None,
        starts_at: at("2026-12-09T04:00:00Z"),
        ends_at: at("2026-12-11T15:00:00Z"),
    })
    .await;
    assert_field_error(after_hours_in_chicago, "starts_at");

    fleet::validate_reservation(&ReservationInput {
        user_id: fixture.executive.id,
        vehicle_id: fixture.vehicle.id,
        driver_id: None,
        starts_at: at("2026-12-08T16:00:00Z"),
        ends_at: at("2026-12-11T15:00:00Z"),
    })
    .await?;
    Ok(())
}

#[laravel::test]
async fn check_in_updates_mileage(_app: Application) -> laravel::Result<()> {
    let fixture = fleet_fixture().await?;
    let booking = book(&fixture, "2026-12-08T09:00:00Z", "2026-12-10T09:00:00Z", "pending").await?;

    let start = fixture.vehicle.mileage;
    fleet::check_out(booking.id, start + 100, 100, "clean").await?;
    fleet::check_in(booking.id, start + 445, 80, "", "").await?;

    assert_eq!(Vehicle::find_or_fail(fixture.vehicle.id).await?.mileage, start + 445);
    assert_eq!(Reservation::find_or_fail(booking.id).await?.status, "completed");
    Ok(())
}

#[laravel::test]
async fn illegal_transition(_app: Application) -> laravel::Result<()> {
    let fixture = fleet_fixture().await?;
    let booking = book(&fixture, "2026-12-08T09:00:00Z", "2026-12-10T09:00:00Z", "pending").await?;

    assert_field_error(fleet::check_in(booking.id, 1, 1, "", "").await, "status");
    Ok(())
}

#[laravel::test]
async fn overlap_off_the_minute_blocks(_app: Application) -> laravel::Result<()> {
    let fixture = fleet_fixture().await?;
    book(&fixture, "2026-12-08T11:00:00Z", "2026-12-08T12:00:00Z", "pending").await?;

    let available = fleet::vehicle_available(
        fixture.vehicle.id,
        at("2026-12-08T10:00:30Z"),
        at("2026-12-08T11:00:30Z"),
        0,
    )
    .await?;

    assert!(
        !available,
        "a request overlapping an existing booking by 30 seconds was reported available"
    );
    Ok(())
}

#[laravel::test]
async fn check_in_below_check_out_odometer_rejected(_app: Application) -> laravel::Result<()> {
    let fixture = fleet_fixture().await?;
    let booking = book(&fixture, "2026-12-08T09:00:00Z", "2026-12-10T09:00:00Z", "pending").await?;
    let start = fixture.vehicle.mileage;
    fleet::check_out(booking.id, start + 1000, 100, "").await?;

    assert_field_error(fleet::check_in(booking.id, start + 10, 80, "", "").await, "odometer");

    assert_eq!(Vehicle::find_or_fail(fixture.vehicle.id).await?.mileage, start);
    Ok(())
}

#[laravel::test]
async fn check_out_below_vehicle_mileage_rejected(_app: Application) -> laravel::Result<()> {
    let fixture = fleet_fixture().await?;
    let mut vehicle = fixture.vehicle.clone();
    update!(vehicle { mileage: 5000 }).await?;
    let booking = book(&fixture, "2026-12-08T09:00:00Z", "2026-12-10T09:00:00Z", "pending").await?;

    assert_field_error(fleet::check_out(booking.id, 10, 100, "").await, "odometer");
    Ok(())
}

#[laravel::test]
async fn fuel_out_of_range_rejected(_app: Application) -> laravel::Result<()> {
    let fixture = fleet_fixture().await?;
    let booking = book(&fixture, "2026-12-08T09:00:00Z", "2026-12-10T09:00:00Z", "pending").await?;

    assert_field_error(
        fleet::check_out(booking.id, fixture.vehicle.mileage, 150, "").await,
        "fuel",
    );
    Ok(())
}

#[laravel::test]
async fn other_companys_vehicle_looks_missing(_app: Application) -> laravel::Result<()> {
    let fixture = fleet_fixture().await?;
    book(&fixture, "2026-12-08T09:00:00Z", "2026-12-10T09:00:00Z", "pending").await?;
    let outsider = User::factory().executive().create().await?;
    let attempt = |vehicle_id| ReservationInput {
        user_id: outsider.id,
        vehicle_id,
        driver_id: None,
        starts_at: at("2026-12-09T09:00:00Z"),
        ends_at: at("2026-12-11T09:00:00Z"),
    };

    let foreign = fleet::validate_reservation(&attempt(fixture.vehicle.id))
        .await
        .expect_err("foreign vehicle rejected");
    let missing = fleet::validate_reservation(&attempt(999_999))
        .await
        .expect_err("missing vehicle rejected");

    let messages = |error: &laravel::Error| {
        error
            .downcast_ref::<InvalidInput>()
            .expect("a validation error")
            .errors()
            .get("vehicle_id")
            .cloned()
    };
    assert_eq!(
        messages(&foreign),
        messages(&missing),
        "another company's booked vehicle must look the same as a vehicle that doesn't exist"
    );
    Ok(())
}
