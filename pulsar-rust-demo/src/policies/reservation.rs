use laravel::auth::Access;

use super::{allowed, at_location};
use crate::models::{Car, Reservation, User};

pub struct ReservationPolicy;

impl ReservationPolicy {
    pub async fn view_any(user: &User) -> laravel::Result<Access> {
        allowed(user, "view reservations").await
    }

    pub async fn view(user: &User, reservation: &Reservation) -> laravel::Result<Access> {
        let car = Car::find_or_fail(reservation.car_id).await?;

        at_location(user, car.location_id, "view reservations").await
    }
}
