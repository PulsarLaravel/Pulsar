use laravel::db::Builder;
use laravel::prelude::*;
use panel::{Field, Resource};

use crate::models::{Car, User};
use crate::policies::CarPolicy;

pub struct CarIdentity;

impl Resource for CarIdentity {
    type Model = Car;
    type User = User;

    fn name() -> &'static str {
        "Car"
    }

    fn fields() -> Vec<Field<Car>> {
        vec![
            Field::number("Year", Car::year),
            Field::text("Make", Car::make),
            Field::text("Model", Car::model),
            Field::text("VIN", Car::vin),
            Field::text("License plate", Car::license_plate),
        ]
    }

    fn query() -> Builder<Car> {
        Car::query()
    }

    async fn authorize_view(user: &User, car: &Car) -> laravel::Result<()> {
        user.authorize(CarPolicy::view, car).await
    }

    async fn authorize_update(user: &User, car: &Car) -> laravel::Result<()> {
        user.authorize(CarPolicy::update, car).await
    }
}

pub struct CarResource;

impl Resource for CarResource {
    type Model = Car;
    type User = User;

    fn name() -> &'static str {
        "Car"
    }

    fn fields() -> Vec<Field<Car>> {
        vec![
            Field::text("License plate", Car::license_plate),
            Field::number("Mileage", Car::mileage),
        ]
    }

    fn query() -> Builder<Car> {
        Car::query()
    }

    async fn authorize_view(user: &User, car: &Car) -> laravel::Result<()> {
        user.authorize(CarPolicy::view, car).await
    }

    async fn authorize_update(user: &User, car: &Car) -> laravel::Result<()> {
        user.authorize(CarPolicy::update, car).await
    }
}
