use std::io::Read;

use laravel::db::{self, Json, seeder};
use laravel::hash;
use laravel::model::{MorphType, create, row};
use laravel::numeric::Decimal;
use laravel::time::civil::Date;
use laravel::time::{SignedDuration, Timestamp};
use serde::Deserialize;
use spatie_medialibrary::{MediaLibrary, ModelRef};
use spatie_tags::{Taggable, Tags};

use crate::fleet::{ReservationInput, validate_reservation};
use crate::models::{Company, Driver, Location, Reservation, Unavailability, Unavailable, User, Vehicle};

const FLEET_SEED: &str = include_str!("../../../docs/fleet-seed.json");

const SHOWCASE_SEED: &[u8] = include_bytes!("../../../docs/showcase-seed.json.gz");

const DAY: i64 = 86_400;

/// Rows per bulk insert, so the widest table stays under SQLite's 32,766 bound parameters.
const CHUNK: usize = 1_000;

#[derive(Deserialize)]
struct FleetSeed {
    seed_now: Timestamp,
    opening_hours: crate::models::OpeningHours,
    companies: Vec<SeedCompany>,
    locations: Vec<SeedLocation>,
    vehicles: Vec<SeedVehicle>,
    drivers: Vec<SeedDriver>,
    users: Vec<SeedUser>,
    unavailabilities: Vec<SeedUnavailability>,
    reservations: Vec<SeedReservation>,
    tags: Vec<SeedTags>,
    media: Vec<SeedMedia>,
}

#[derive(Deserialize)]
struct SeedMedia {
    model_type: String,
    model_id: i64,
    collection: String,
    file: String,
}

const FLEET_MEDIA: [(&str, &[u8]); 3] = [
    (
        "acme-logo.png",
        include_bytes!("../../../docs/fleet-media/acme-logo.png"),
    ),
    (
        "vehicle-1-front.jpg",
        include_bytes!("../../../docs/fleet-media/vehicle-1-front.jpg"),
    ),
    (
        "vehicle-1-registration.pdf",
        include_bytes!("../../../docs/fleet-media/vehicle-1-registration.pdf"),
    ),
];

#[derive(Deserialize)]
struct SeedCompany {
    id: u64,
    name: String,
    primary_contact: String,
    phone: String,
    website: String,
}

#[derive(Deserialize)]
struct SeedLocation {
    id: u64,
    company_id: u64,
    name: String,
    address: String,
    city: String,
    timezone: String,
    phone: String,
    #[serde(default = "no_translations")]
    pickup_instructions: serde_json::Value,
}

fn no_translations() -> serde_json::Value {
    serde_json::json!({})
}

#[derive(Deserialize)]
struct SeedVehicle {
    id: u64,
    location_id: u64,
    year: i64,
    make: String,
    model: String,
    vin: String,
    license_plate: String,
    color: String,
    mileage: i64,
    fuel_type: String,
    seats: i64,
    status: String,
    #[serde(default)]
    notes: String,
}

#[derive(Deserialize)]
struct SeedTags {
    taggable_type: String,
    taggable_id: i64,
    r#type: String,
    names: Vec<String>,
}

#[derive(Deserialize)]
struct SeedDriver {
    id: u64,
    location_id: u64,
    name: String,
    phone: String,
    email: String,
    license_number: String,
    license_expiry: Date,
    rating: String,
    status: String,
}

#[derive(Deserialize)]
struct SeedUser {
    id: u64,
    company_id: Option<u64>,
    name: String,
    email: String,
    title: String,
    phone: String,
}

#[derive(Deserialize)]
struct SeedUnavailability {
    id: u64,
    unavailable_type: String,
    unavailable_id: u64,
    starts_at: Timestamp,
    ends_at: Timestamp,
    reason: String,
    notes: String,
}

#[derive(Deserialize)]
struct SeedReservation {
    id: u64,
    user_id: u64,
    vehicle_id: u64,
    driver_id: Option<u64>,
    starts_at: Timestamp,
    ends_at: Timestamp,
    status: String,
    flight_number: Option<String>,
    check_out_odometer: Option<i64>,
    check_in_odometer: Option<i64>,
}

const FLEET_TABLES: [&str; 11] = [
    "media",
    "activity_log",
    "taggables",
    "tags",
    "reservations",
    "unavailabilities",
    "users",
    "drivers",
    "vehicles",
    "locations",
    "companies",
];

#[seeder(without_events)]
pub async fn fleet() -> laravel::Result<()> {
    let seed: FleetSeed = serde_json::from_str(FLEET_SEED)?;

    clear_fleet().await?;
    seed_dataset(seed, true).await?;
    super::roles::seed_roles().await?;

    Ok(())
}

pub(super) async fn seed_showcase_data(now: Timestamp) -> laravel::Result<()> {
    let mut json = String::new();
    flate2::read::GzDecoder::new(SHOWCASE_SEED).read_to_string(&mut json)?;
    let seed: FleetSeed = serde_json::from_str(&json)?;

    insert_dataset(seed.shifted_to(now)?).await
}

impl FleetSeed {
    fn shifted_to(mut self, now: Timestamp) -> laravel::Result<Self> {
        let days = now.as_second().div_euclid(DAY) - self.seed_now.as_second().div_euclid(DAY);
        let shift = SignedDuration::from_secs(days * DAY);
        self.seed_now = self.seed_now.checked_add(shift)?;
        for reservation in &mut self.reservations {
            reservation.starts_at = reservation.starts_at.checked_add(shift)?;
            reservation.ends_at = reservation.ends_at.checked_add(shift)?;
        }
        for unavailability in &mut self.unavailabilities {
            unavailability.starts_at = unavailability.starts_at.checked_add(shift)?;
            unavailability.ends_at = unavailability.ends_at.checked_add(shift)?;
        }

        Ok(self)
    }
}

async fn seed_dataset(seed: FleetSeed, validate: bool) -> laravel::Result<()> {
    for company in seed.companies {
        create!(Company {
            id: company.id,
            name: company.name,
            primary_contact: company.primary_contact,
            phone: company.phone,
            website: company.website,
        })
        .await?;
    }

    for location in seed.locations {
        let opening_hours = Json(seed.opening_hours.clone());
        create!(Location {
            id: location.id,
            company_id: location.company_id,
            name: location.name,
            address: location.address,
            city: location.city,
            timezone: location.timezone,
            phone: location.phone,
            opening_hours: opening_hours,
            pickup_instructions: Json(location.pickup_instructions),
        })
        .await?;
    }

    for vehicle in seed.vehicles {
        create!(Vehicle {
            id: vehicle.id,
            location_id: vehicle.location_id,
            year: vehicle.year,
            make: vehicle.make,
            model: vehicle.model,
            vin: vehicle.vin,
            license_plate: vehicle.license_plate,
            color: vehicle.color,
            mileage: vehicle.mileage,
            fuel_type: vehicle.fuel_type,
            seats: vehicle.seats,
            status: vehicle.status,
            notes: vehicle.notes,
        })
        .await?;
    }

    for driver in seed.drivers {
        let rating: Decimal = driver.rating.parse()?;
        create!(Driver {
            id: driver.id,
            location_id: driver.location_id,
            name: driver.name,
            phone: driver.phone,
            email: driver.email,
            license_number: driver.license_number,
            license_expiry: driver.license_expiry,
            rating: rating,
            status: driver.status,
        })
        .await?;
    }

    let password = hash::make("password").await?;
    for user in seed.users {
        create!(User {
            id: user.id,
            company_id: user.company_id,
            name: user.name,
            email: user.email,
            email_verified_at: Some(seed.seed_now),
            password: password.clone(),
            title: user.title,
            phone: user.phone,
        })
        .await?;
    }

    for unavailability in seed.unavailabilities {
        seed_unavailability(unavailability).await?;
    }

    for reservation in seed.reservations {
        seed_reservation(reservation, validate).await?;
    }

    seed_tags_and_media(seed.tags, seed.media).await
}

/// Inserts a big dataset in multi-row statements, without validating its bookings.
async fn insert_dataset(seed: FleetSeed) -> laravel::Result<()> {
    let mut companies = seed.companies.into_iter().map(|company| {
        row!(Company {
            id: company.id,
            name: company.name,
            primary_contact: company.primary_contact,
            phone: company.phone,
            website: company.website,
        })
    });
    while Company::insert(companies.by_ref().take(CHUNK)).await? > 0 {}

    let opening_hours = seed.opening_hours;
    let mut locations = seed.locations.into_iter().map(|location| {
        row!(Location {
            id: location.id,
            company_id: location.company_id,
            name: location.name,
            address: location.address,
            city: location.city,
            timezone: location.timezone,
            phone: location.phone,
            opening_hours: Json(opening_hours.clone()),
            pickup_instructions: Json(location.pickup_instructions),
        })
    });
    while Location::insert(locations.by_ref().take(CHUNK)).await? > 0 {}

    let mut vehicles = seed.vehicles.into_iter().map(|vehicle| {
        row!(Vehicle {
            id: vehicle.id,
            location_id: vehicle.location_id,
            year: vehicle.year,
            make: vehicle.make,
            model: vehicle.model,
            vin: vehicle.vin,
            license_plate: vehicle.license_plate,
            color: vehicle.color,
            mileage: vehicle.mileage,
            fuel_type: vehicle.fuel_type,
            seats: vehicle.seats,
            status: vehicle.status,
            notes: vehicle.notes,
        })
    });
    while Vehicle::insert(vehicles.by_ref().take(CHUNK)).await? > 0 {}

    let drivers = seed
        .drivers
        .into_iter()
        .map(|driver| {
            let rating: Decimal = driver.rating.parse()?;
            Ok(row!(Driver {
                id: driver.id,
                location_id: driver.location_id,
                name: driver.name,
                phone: driver.phone,
                email: driver.email,
                license_number: driver.license_number,
                license_expiry: driver.license_expiry,
                rating: rating,
                status: driver.status,
            }))
        })
        .collect::<laravel::Result<Vec<_>>>()?;
    let mut drivers = drivers.into_iter();
    while Driver::insert(drivers.by_ref().take(CHUNK)).await? > 0 {}

    let password = hash::make("password").await?;
    let mut users = seed.users.into_iter().map(|user| {
        row!(User {
            id: user.id,
            company_id: user.company_id,
            name: user.name,
            email: user.email,
            email_verified_at: Some(seed.seed_now),
            password: password.clone(),
            title: user.title,
            phone: user.phone,
        })
    });
    while User::insert(users.by_ref().take(CHUNK)).await? > 0 {}

    let unavailabilities = seed
        .unavailabilities
        .into_iter()
        .map(|row| {
            let Some(unavailable_type) = MorphType::<Unavailable>::parse(&row.unavailable_type) else {
                return Err(laravel::Error::msg(format!(
                    "{} can't be unavailable",
                    row.unavailable_type
                )));
            };
            Ok(row!(Unavailability {
                id: row.id,
                unavailable_type: unavailable_type,
                unavailable_id: row.unavailable_id,
                starts_at: row.starts_at,
                ends_at: row.ends_at,
                reason: row.reason,
                notes: row.notes,
            }))
        })
        .collect::<laravel::Result<Vec<_>>>()?;
    let mut unavailabilities = unavailabilities.into_iter();
    while Unavailability::insert(unavailabilities.by_ref().take(CHUNK)).await? > 0 {}

    let mut reservations = seed.reservations.into_iter().map(|row| {
        let checked_out = row.status == "active" || row.status == "completed";
        let checked_in = row.status == "completed";
        row!(Reservation {
            id: row.id,
            user_id: row.user_id,
            vehicle_id: row.vehicle_id,
            driver_id: row.driver_id,
            starts_at: row.starts_at,
            ends_at: row.ends_at,
            status: row.status,
            flight_number: row.flight_number,
            check_out_at: checked_out.then_some(row.starts_at),
            check_out_odometer: row.check_out_odometer,
            check_out_fuel: checked_out.then_some(100_i64),
            check_in_at: checked_in.then_some(row.ends_at),
            check_in_odometer: row.check_in_odometer,
            check_in_fuel: checked_in.then_some(85_i64),
        })
    });
    while Reservation::insert(reservations.by_ref().take(CHUNK)).await? > 0 {}

    seed_tags_and_media(seed.tags, seed.media).await
}

async fn seed_tags_and_media(tags: Vec<SeedTags>, media: Vec<SeedMedia>) -> laravel::Result<()> {
    let tag_store = Tags::new("en")?;
    for assigned in tags {
        let names: Vec<&str> = assigned.names.iter().map(String::as_str).collect();
        Taggable::new(&assigned.taggable_type, assigned.taggable_id)
            .sync_names_with_type(&tag_store, &names, Some(&assigned.r#type))
            .await?;
    }
    for media in media {
        seed_media(media).await?;
    }

    Ok(())
}

async fn seed_media(media: SeedMedia) -> laravel::Result<()> {
    let Some((_, content)) = FLEET_MEDIA.iter().find(|(name, _)| *name == media.file) else {
        return Err(laravel::Error::msg(format!("fleet media {} is missing", media.file)));
    };
    let library = laravel::resolve::<MediaLibrary>().await?;
    library
        .add_media_from_bytes(
            &ModelRef::new(media.model_type, media.model_id),
            media.file,
            content.to_vec(),
        )
        .to_media_collection(&media.collection, None)
        .await?;

    Ok(())
}

async fn seed_unavailability(row: SeedUnavailability) -> laravel::Result<()> {
    if row.unavailable_type == "vehicle" {
        let vehicle = Vehicle::find_or_fail(row.unavailable_id).await?;
        create!(Unavailability {
            id: row.id,
            unavailable: &vehicle,
            starts_at: row.starts_at,
            ends_at: row.ends_at,
            reason: row.reason,
            notes: row.notes,
        })
        .await?;
        return Ok(());
    }

    let driver = Driver::find_or_fail(row.unavailable_id).await?;
    create!(Unavailability {
        id: row.id,
        unavailable: &driver,
        starts_at: row.starts_at,
        ends_at: row.ends_at,
        reason: row.reason,
        notes: row.notes,
    })
    .await?;
    Ok(())
}

async fn seed_reservation(row: SeedReservation, validate: bool) -> laravel::Result<()> {
    if validate {
        validate_reservation(&ReservationInput {
            user_id: row.user_id,
            vehicle_id: row.vehicle_id,
            driver_id: row.driver_id,
            starts_at: row.starts_at,
            ends_at: row.ends_at,
        })
        .await?;
    }

    let checked_out = row.status == "active" || row.status == "completed";
    let checked_in = row.status == "completed";

    create!(Reservation {
        id: row.id,
        user_id: row.user_id,
        vehicle_id: row.vehicle_id,
        driver_id: row.driver_id,
        starts_at: row.starts_at,
        ends_at: row.ends_at,
        status: row.status,
        flight_number: row.flight_number,
        check_out_at: checked_out.then_some(row.starts_at),
        check_out_odometer: row.check_out_odometer,
        check_out_fuel: checked_out.then_some(100_i64),
        check_in_at: checked_in.then_some(row.ends_at),
        check_in_odometer: row.check_in_odometer,
        check_in_fuel: checked_in.then_some(85_i64),
    })
    .await?;
    Ok(())
}

async fn clear_fleet() -> laravel::Result<()> {
    for table in FLEET_TABLES {
        db::table(table).truncate().await?;
    }

    Ok(())
}
