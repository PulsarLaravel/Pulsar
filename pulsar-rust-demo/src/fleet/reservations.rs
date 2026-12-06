use laravel::db;
use laravel::model::update;
use laravel::time::Timestamp;
use laravel::validation::InvalidInput;
use spatie_opening_hours::chrono::DateTime;

use crate::fleet::{driver_available, vehicle_available};
use crate::models::{Driver, Location, Reservation, User, Vehicle};

pub struct ReservationInput {
    pub user_id: u64,
    pub vehicle_id: u64,
    pub driver_id: Option<u64>,
    pub starts_at: Timestamp,
    pub ends_at: Timestamp,
}

pub async fn validate_reservation(input: &ReservationInput) -> laravel::Result<()> {
    let mut errors = InvalidInput::new();

    if input.ends_at <= input.starts_at {
        errors.add("ends_at", "The return must be after the pickup.");
        return Err(errors.into());
    }

    let user = User::find(input.user_id).await?;
    let vehicle = Vehicle::find(input.vehicle_id).await?;
    if user.is_none() {
        errors.add("user_id", "That executive does not exist.");
    }
    if vehicle.is_none() {
        errors.add("vehicle_id", "That vehicle does not exist.");
    }
    let (Some(user), Some(vehicle)) = (user, vehicle) else {
        return Err(errors.into());
    };

    let location = Location::find_or_fail(vehicle.location_id).await?;

    if user.company_id != Some(location.company_id) {
        errors.add("vehicle_id", "That vehicle does not exist.");
        return Err(errors.into());
    }
    if !vehicle_available(vehicle.id, input.starts_at, input.ends_at, 0).await? {
        errors.add("vehicle_id", "That vehicle is not available for those dates.");
    }
    if !open_at(&location, input.starts_at)? {
        errors.add("starts_at", "The pickup is outside the location's opening hours.");
    }
    validate_driver(input, &location, &mut errors).await?;

    if errors.is_empty() {
        return Ok(());
    }
    Err(errors.into())
}

async fn validate_driver(
    input: &ReservationInput,
    location: &Location,
    errors: &mut InvalidInput,
) -> laravel::Result<()> {
    let Some(driver_id) = input.driver_id else {
        return Ok(());
    };
    let Some(driver) = Driver::find(driver_id).await? else {
        errors.add("driver_id", "That driver does not exist.");
        return Ok(());
    };

    if driver.location_id != location.id {
        errors.add("driver_id", "That driver is based at another location.");
        return Ok(());
    }
    if !driver_available(driver.id, input.starts_at, input.ends_at, 0).await? {
        errors.add("driver_id", "That driver is not available for those dates.");
    }
    Ok(())
}

fn open_at(location: &Location, moment: Timestamp) -> laravel::Result<bool> {
    if location.opening_hours.is_empty() {
        return Ok(true);
    }

    let hours = super::hours::parse_hours(location)?;
    let instant = DateTime::from_timestamp(moment.as_second(), 0)
        .ok_or_else(|| laravel::Error::msg("pickup time out of range"))?;

    Ok(hours.is_open_at(&instant))
}

pub async fn check_out(reservation_id: u64, odometer: i64, fuel: i64, notes: &str) -> laravel::Result<()> {
    db::transaction(async |_| {
        let mut reservation = reservation_in(reservation_id, "pending").await?;
        let vehicle = Vehicle::find_or_fail(reservation.vehicle_id).await?;
        check_readings(odometer, vehicle.mileage, "the vehicle's recorded mileage", fuel)?;
        update!(reservation {
            status: "active",
            check_out_at: Some(laravel::now()),
            check_out_odometer: Some(odometer),
            check_out_fuel: Some(fuel),
            check_out_notes: notes,
        })
        .await?;
        Ok(())
    })
    .await
}

pub async fn check_in(reservation_id: u64, odometer: i64, fuel: i64, notes: &str, damage: &str) -> laravel::Result<()> {
    db::transaction(async |_| {
        let mut reservation = reservation_in(reservation_id, "active").await?;
        let mut vehicle = Vehicle::find_or_fail(reservation.vehicle_id).await?;
        let checked_out = reservation.check_out_odometer.unwrap_or(vehicle.mileage);
        check_readings(odometer, checked_out, "the check-out reading", fuel)?;
        let damage_report = (!damage.is_empty()).then(|| damage.to_string());
        update!(reservation {
            status: "completed",
            check_in_at: Some(laravel::now()),
            check_in_odometer: Some(odometer),
            check_in_fuel: Some(fuel),
            check_in_notes: notes,
            damage_report: damage_report,
        })
        .await?;
        update!(vehicle { mileage: odometer }).await?;
        Ok(())
    })
    .await
}

pub async fn cancel(reservation_id: u64) -> laravel::Result<()> {
    db::transaction(async |_| {
        let mut reservation = reservation_in(reservation_id, "pending").await?;
        update!(reservation { status: "cancelled" }).await?;
        Ok(())
    })
    .await
}

fn check_readings(odometer: i64, minimum: i64, minimum_label: &str, fuel: i64) -> laravel::Result<()> {
    let mut errors = InvalidInput::new();
    if odometer < minimum {
        errors.add(
            "odometer",
            format!("The odometer can't read less than {minimum_label} ({minimum})."),
        );
    }
    if !(0..=100).contains(&fuel) {
        errors.add("fuel", "Fuel must be between 0 and 100 percent.");
    }
    if errors.is_empty() {
        return Ok(());
    }
    Err(errors.into())
}

pub async fn assign_driver(reservation_id: u64, driver_id: u64) -> laravel::Result<()> {
    db::transaction(async |_| {
        let mut reservation = reservation_in(reservation_id, "pending").await?;
        let vehicle = Vehicle::find_or_fail(reservation.vehicle_id).await?;
        let Some(driver) = Driver::find(driver_id).await? else {
            return Err(InvalidInput::new()
                .with("driver_id", "That driver does not exist.")
                .into());
        };
        if driver.location_id != vehicle.location_id {
            return Err(InvalidInput::new()
                .with("driver_id", "That driver is based at another location.")
                .into());
        }
        if !driver_available(driver.id, reservation.starts_at, reservation.ends_at, reservation.id).await? {
            return Err(InvalidInput::new()
                .with("driver_id", "That driver is not available for those dates.")
                .into());
        }
        update!(reservation {
            driver_id: Some(driver.id)
        })
        .await?;
        Ok(())
    })
    .await
}

pub async fn remove_driver(reservation_id: u64) -> laravel::Result<()> {
    db::transaction(async |_| {
        let mut reservation = reservation_in(reservation_id, "pending").await?;
        update!(reservation { driver_id: None::<u64> }).await?;
        Ok(())
    })
    .await
}

async fn reservation_in(reservation_id: u64, required_status: &str) -> laravel::Result<Reservation> {
    let reservation = Reservation::find_or_fail(reservation_id).await?;
    if reservation.status != required_status {
        let message = format!("A {} reservation can't make that change.", reservation.status);
        return Err(InvalidInput::new().with("status", message).into());
    }
    Ok(reservation)
}
