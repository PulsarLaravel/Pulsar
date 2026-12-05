use std::future::Future;
use std::pin::Pin;

use laravel::auth::Access;
use laravel::db::{self, Builder, col};
use laravel::model::MorphType;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::time::tz::TimeZone;
use panel::{Field, Filter, Lens, Resource, SelectOption};
use serde_json::json;

use super::locations::company_location_ids;
use super::{LocationsResource, UnavailabilitiesResource};
use crate::models::{Car, Reservation, Unavailability, User};
use crate::policies::CarPolicy;

pub struct CarsResource;

impl Resource for CarsResource {
    type Model = Car;
    type User = User;

    const KEY: &'static str = "cars";
    const LABEL: &'static str = "Cars";
    const NAME: &'static str = "Car";

    fn fields() -> Vec<Field<Car, User>> {
        vec![
            Field::number("Year", Car::year).required().min(1990).max(2100),
            Field::text("Make", Car::make).required().max(60).searchable(),
            Field::text("Model", Car::model).required().max(60).searchable(),
            Field::text("VIN", Car::vin)
                .required()
                .max(17)
                .unique()
                .searchable()
                .hide_from_index(),
            Field::text("License plate", Car::license_plate)
                .required()
                .max(12)
                .unique()
                .searchable()
                .messages([
                    ("required", "Every car needs a license plate."),
                    ("unique", "That plate is already registered to another car."),
                ]),
            Field::belongs_to::<LocationsResource>("Location", Car::location_id)
                .required()
                .filterable(),
            Field::color("Color", Car::color).hide_from_index(),
            Field::number("Mileage", Car::mileage)
                .required()
                .min(0)
                .suffix("mi")
                .grouped(),
            Field::select("Fuel type", Car::fuel_type, fuel_options)
                .required()
                .filterable(),
            Field::number("Seats", Car::seats)
                .required()
                .min(1)
                .max(9)
                .hide_from_index(),
            Field::badge("Status", Car::status)
                .map([("available", "success"), ("out", "info"), ("maintenance", "warning")])
                .filterable(),
            Field::datetime("Updated", Car::updated_at),
            Field::morph_many::<UnavailabilitiesResource>("Unavailabilities", "unavailable"),
        ]
    }

    fn filters() -> Vec<Filter<Car, User>> {
        vec![Filter::date_range("available", "Available between", available_between)]
    }

    fn lenses() -> Vec<Lens<Car, User>> {
        vec![
            Lens::new("high-mileage", "High mileage", |_user, query| {
                query.filter(Car::mileage.ge(20_000)).order_by(Car::mileage.desc())
            })
            .fields(vec![
                Field::number("Year", Car::year),
                Field::text("Make", Car::make),
                Field::text("Model", Car::model),
                Field::text("License plate", Car::license_plate),
                Field::belongs_to::<LocationsResource>("Location", Car::location_id),
                Field::number("Mileage", Car::mileage).suffix("mi").grouped(),
            ]),
        ]
    }

    fn query() -> Builder<Car> {
        Car::query()
    }

    fn record_id(car: &Car) -> u64 {
        car.id
    }

    fn title(car: &Car) -> String {
        format!("{} {} {} · {}", car.year, car.make, car.model, car.license_plate)
    }

    async fn scope(user: &User, query: Builder<Car>) -> laravel::Result<Builder<Car>> {
        let Some(ids) = company_location_ids(user).await? else {
            return Ok(query);
        };

        Ok(query.filter(Car::location_id.is_in(ids)))
    }

    async fn view_any(user: &User) -> laravel::Result<Access> {
        CarPolicy::view_any(user).await
    }

    async fn create(user: &User) -> laravel::Result<Access> {
        CarPolicy::create(user).await
    }

    async fn view(user: &User, car: &Car) -> laravel::Result<Access> {
        CarPolicy::view(user, car).await
    }

    async fn update(user: &User, car: &Car) -> laravel::Result<Access> {
        CarPolicy::update(user, car).await
    }

    async fn delete(user: &User, car: &Car) -> laravel::Result<Access> {
        CarPolicy::delete(user, car).await
    }
}

fn fuel_options(_user: &User) -> Pin<Box<dyn Future<Output = laravel::Result<Vec<SelectOption>>> + Send + '_>> {
    Box::pin(async {
        Ok(vec![
            SelectOption {
                value: json!("gas"),
                label: "Gas".to_owned(),
            },
            SelectOption {
                value: json!("diesel"),
                label: "Diesel".to_owned(),
            },
            SelectOption {
                value: json!("hybrid"),
                label: "Hybrid".to_owned(),
            },
            SelectOption {
                value: json!("ev"),
                label: "EV".to_owned(),
            },
        ])
    })
}

fn midnight(date: Date) -> Option<Timestamp> {
    date.to_zoned_datetime(TimeZone::UTC)
        .ok()
        .map(|zoned| zoned.timestamp())
}

fn available_between(_user: &User, query: Builder<Car>, from: Option<Date>, to: Option<Date>) -> Builder<Car> {
    let start = from.and_then(midnight);
    let end = to.and_then(|to| to.tomorrow().ok()).and_then(midnight);
    let mut unavailable = Unavailability::query()
        .filter(Unavailability::unavailable_type.eq(MorphType::of::<Car>()))
        .filter(col("unavailabilities.unavailable_id").eq(col("cars.id")));
    let mut reserved = Reservation::query()
        .filter(Reservation::status.is_in(vec!["pending", "active"]))
        .filter(col("reservations.car_id").eq(col("cars.id")));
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
