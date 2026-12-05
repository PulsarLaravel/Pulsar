use laravel::auth::Access;

use super::{allowed, at_location};
use crate::models::{Car, Reservation, User};

pub struct CarPolicy;

impl CarPolicy {
    pub async fn view_any(user: &User) -> laravel::Result<Access> {
        allowed(user, "view cars").await
    }

    pub async fn create(user: &User) -> laravel::Result<Access> {
        allowed(user, "create cars").await
    }

    pub async fn view(user: &User, car: &Car) -> laravel::Result<Access> {
        at_location(user, car.location_id, "view cars").await
    }

    pub async fn update(user: &User, car: &Car) -> laravel::Result<Access> {
        at_location(user, car.location_id, "update cars").await
    }

    pub async fn delete(user: &User, car: &Car) -> laravel::Result<Access> {
        let access = at_location(user, car.location_id, "delete cars").await?;
        if !access.allowed() {
            return Ok(access);
        }
        let reserved = Reservation::query()
            .filter(Reservation::car_id.eq(car.id))
            .exists()
            .await?;
        if reserved {
            return Ok(Access::deny("This car has reservations and can't be deleted."));
        }

        Ok(Access::allow())
    }
}
