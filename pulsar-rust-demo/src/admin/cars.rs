use std::future::Future;
use std::pin::Pin;

use laravel::auth::Access;
use laravel::db::Builder;
use panel::{Field, Resource, SelectOption};
use serde_json::json;

use crate::models::{Car, Location, User};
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
            Field::select("Location", Car::location_id, location_options).required(),
            Field::text("Color", Car::color).max(30).hide_from_index(),
            Field::number("Mileage", Car::mileage)
                .required()
                .min(0)
                .suffix("mi")
                .grouped(),
            Field::select("Fuel type", Car::fuel_type, fuel_options).required(),
            Field::number("Seats", Car::seats)
                .required()
                .min(1)
                .max(9)
                .hide_from_index(),
            Field::text("Status", Car::status).hide_from_form(),
            Field::datetime("Updated", Car::updated_at),
        ]
    }

    fn query() -> Builder<Car> {
        Car::query()
    }

    fn record_id(car: &Car) -> u64 {
        car.id
    }

    async fn scope(user: &User, query: Builder<Car>) -> laravel::Result<Builder<Car>> {
        let Some(company_id) = user.company_id else {
            return Ok(query);
        };
        let locations = Location::query()
            .filter(Location::company_id.eq(company_id))
            .get()
            .await?;
        let ids: Vec<u64> = locations.iter().map(|location| location.id).collect();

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

fn location_options(user: &User) -> Pin<Box<dyn Future<Output = laravel::Result<Vec<SelectOption>>> + Send + '_>> {
    Box::pin(async move {
        let mut query = Location::query();
        if let Some(company_id) = user.company_id {
            query = query.filter(Location::company_id.eq(company_id));
        }
        let locations = query.order_by(Location::name).get().await?;

        Ok(locations
            .into_iter()
            .map(|location| SelectOption {
                value: json!(location.id),
                label: location.name,
            })
            .collect())
    })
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
