use std::future::Future;
use std::pin::Pin;

use laravel::auth::Access;
use laravel::db::{self, Builder, col};
use laravel::model::MorphType;
use laravel::model::create;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::time::tz::TimeZone;
use laravel::validation::InvalidInput;
use panel::{Action, ActionInput, Field, Filter, Kind, Lens, Message, NotificationAction, Resource, SelectOption};
use serde_json::json;

use super::locations::company_location_ids;
use super::{LocationsResource, ReservationsResource, UnavailabilitiesResource};
use crate::models::{Location, Reservation, Unavailability, User, Vehicle};
use crate::policies::VehiclePolicy;

pub struct VehiclesResource;

impl Resource for VehiclesResource {
    type Model = Vehicle;
    type User = User;

    const KEY: &'static str = "vehicles";
    const LABEL: &'static str = "Vehicles";
    const GROUP: Option<&'static str> = Some("Fleet");
    const ICON: Option<&'static str> = Some("car");
    const NAME: &'static str = "Vehicle";

    fn fields() -> Vec<Field<Vehicle, User>> {
        vec![
            Field::number("Year", Vehicle::year).required().min(1990).max(2100),
            Field::text("Make", Vehicle::make).required().max(60).searchable(),
            Field::text("Model", Vehicle::model).required().max(60).searchable(),
            Field::text("VIN", Vehicle::vin)
                .required()
                .max(17)
                .unique()
                .searchable()
                .hide_from_index(),
            Field::text("License plate", Vehicle::license_plate)
                .required()
                .max(12)
                .unique()
                .searchable()
                .messages([
                    ("required", "Every vehicle needs a license plate."),
                    ("unique", "That plate is already registered to another vehicle."),
                ]),
            Field::belongs_to::<LocationsResource>("Location", Vehicle::location_id)
                .required()
                .filterable()
                .parent(),
            Field::color("Color", Vehicle::color).hide_from_index(),
            Field::number("Mileage", Vehicle::mileage)
                .required()
                .min(0)
                .suffix("mi")
                .grouped(),
            Field::select("Fuel type", Vehicle::fuel_type, fuel_options)
                .required()
                .filterable(),
            Field::number("Seats", Vehicle::seats)
                .required()
                .min(1)
                .max(9)
                .hide_from_index(),
            Field::badge("Status", Vehicle::status)
                .map([("available", "success"), ("out", "info"), ("maintenance", "warning")])
                .filterable(),
            panel::tags::field::<VehiclesResource>("Features", "features", "features"),
            Field::markdown("Notes", Vehicle::notes),
            panel::media::images("Photos", "photos").accept(["image/jpeg", "image/png"]),
            panel::media::file("Registration", "registration").accept(["application/pdf"]),
            Field::datetime("Updated", Vehicle::updated_at),
            Field::has_many::<ReservationsResource>("Reservations", Reservation::vehicle_id).tab("Bookings"),
            Field::morph_many::<UnavailabilitiesResource>("Unavailabilities", "unavailable").tab("Bookings"),
            panel::activity::field::<super::FleetActivity, Vehicle>().collapsed(),
        ]
    }

    fn filters() -> Vec<Filter<Vehicle, User>> {
        vec![
            Filter::date_range("available", "Available between", available_between),
            panel::tags::filter::<VehiclesResource>("feature", "Feature", "features"),
        ]
    }

    fn actions() -> Vec<Action<Vehicle, User>> {
        vec![
            Action::new("take-out-of-rotation", "Take out of rotation", take_out_of_rotation)
                .bulk()
                .fields(vec![
                    Field::date_input("From", "from").required(),
                    Field::date_input("Until", "until").required(),
                    Field::select_input("Reason", "reason", rotation_reasons).required(),
                ]),
        ]
    }

    fn lenses() -> Vec<Lens<Vehicle, User>> {
        vec![
            Lens::new("high-mileage", "High mileage", |_user, query| {
                query
                    .filter(Vehicle::mileage.ge(20_000))
                    .order_by(Vehicle::mileage.desc())
            })
            .fields(vec![
                Field::number("Year", Vehicle::year),
                Field::text("Make", Vehicle::make),
                Field::text("Model", Vehicle::model),
                Field::text("License plate", Vehicle::license_plate),
                Field::belongs_to::<LocationsResource>("Location", Vehicle::location_id),
                Field::number("Mileage", Vehicle::mileage).suffix("mi").grouped(),
            ]),
        ]
    }

    fn query() -> Builder<Vehicle> {
        Vehicle::query()
    }

    fn record_id(vehicle: &Vehicle) -> u64 {
        vehicle.id
    }

    fn title(vehicle: &Vehicle) -> String {
        format!(
            "{} {} {} · {}",
            vehicle.year, vehicle.make, vehicle.model, vehicle.license_plate
        )
    }

    async fn scope(_user: &User, query: Builder<Vehicle>) -> laravel::Result<Builder<Vehicle>> {
        let Some(ids) = company_location_ids().await? else {
            return Ok(query);
        };

        Ok(query.filter(Vehicle::location_id.is_in(ids)))
    }

    async fn view_any(user: &User) -> laravel::Result<Access> {
        VehiclePolicy::view_any(user).await
    }

    async fn create(user: &User) -> laravel::Result<Access> {
        VehiclePolicy::create(user).await
    }

    async fn view(user: &User, vehicle: &Vehicle) -> laravel::Result<Access> {
        VehiclePolicy::view(user, vehicle).await
    }

    async fn update(user: &User, vehicle: &Vehicle) -> laravel::Result<Access> {
        VehiclePolicy::update(user, vehicle).await
    }

    async fn delete(user: &User, vehicle: &Vehicle) -> laravel::Result<Access> {
        VehiclePolicy::delete(user, vehicle).await
    }
}

fn fuel_options(_user: &User) -> Pin<Box<dyn Future<Output = laravel::Result<Vec<SelectOption>>> + Send + '_>> {
    Box::pin(async {
        Ok(vec![
            SelectOption::new(json!("gas"), "Gas".to_owned()),
            SelectOption::new(json!("diesel"), "Diesel".to_owned()),
            SelectOption::new(json!("hybrid"), "Hybrid".to_owned()),
            SelectOption::new(json!("ev"), "EV".to_owned()),
        ])
    })
}

fn midnight(date: Date) -> Option<Timestamp> {
    date.to_zoned_datetime(TimeZone::UTC)
        .ok()
        .map(|zoned| zoned.timestamp())
}

fn available_between(_user: &User, query: Builder<Vehicle>, from: Option<Date>, to: Option<Date>) -> Builder<Vehicle> {
    let start = from.and_then(midnight);
    let end = to.and_then(|to| to.tomorrow().ok()).and_then(midnight);
    let mut unavailable = Unavailability::query()
        .filter(Unavailability::unavailable_type.eq(MorphType::of::<Vehicle>()))
        .filter(col("unavailabilities.unavailable_id").eq(col("vehicles.id")));
    let mut reserved = Reservation::query()
        .filter(Reservation::status.is_in(vec!["pending", "active"]))
        .filter(col("reservations.vehicle_id").eq(col("vehicles.id")));
    if let Some(end) = end {
        unavailable = unavailable.filter(Unavailability::starts_at.lt(end));
        reserved = reserved.filter(Reservation::starts_at.lt(end));
    }
    if let Some(start) = start {
        unavailable = unavailable.filter(Unavailability::ends_at.gt(start));
        reserved = reserved.filter(Reservation::ends_at.gt(start));
    }

    query.filter(!db::exists(unavailable)).filter(!db::exists(reserved))
}

fn rotation_reasons(_user: &User) -> Pin<Box<dyn Future<Output = laravel::Result<Vec<SelectOption>>> + Send + '_>> {
    Box::pin(async {
        Ok(["cleaning", "maintenance", "other"]
            .into_iter()
            .map(|reason| {
                let mut label = reason.to_owned();
                label[..1].make_ascii_uppercase();
                SelectOption::new(json!(reason), label)
            })
            .collect())
    })
}

async fn take_out_of_rotation(user: User, vehicle: Vehicle, input: ActionInput) -> laravel::Result<()> {
    let (Some(from), Some(until)) = (input.date("from"), input.date("until")) else {
        return Err(laravel::Error::msg("take out of rotation needs both dates"));
    };
    if until < from {
        return Err(InvalidInput::new()
            .with("until", "The until date must be on or after the from date.")
            .into());
    }
    let (Some(starts_at), Some(ends_at)) = (midnight(from), until.tomorrow().ok().and_then(midnight)) else {
        return Err(laravel::Error::msg("rotation dates out of range"));
    };
    create!(Unavailability {
        unavailable: &vehicle,
        starts_at: starts_at,
        ends_at: ends_at,
        reason: input.text("reason"),
    })
    .await?;

    let location = Location::find_or_fail(vehicle.location_id).await?;
    panel::notify(
        &user,
        Message {
            text: format!("{} is out of rotation", vehicle.license_plate),
            icon: Some("wrench".into()),
            kind: Kind::Warning,
            action: Some(NotificationAction {
                label: "View".into(),
                url: format!("/admin/resources/vehicles/{}", vehicle.id),
                new_tab: false,
            }),
            team: Some(location.company_id.to_string()),
        },
    )
    .await
}
