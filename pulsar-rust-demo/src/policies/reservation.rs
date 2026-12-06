use laravel::auth::Access;

use super::{allowed, at_location};
use crate::models::{Reservation, User, Vehicle};

pub struct ReservationPolicy;

impl ReservationPolicy {
    pub async fn view_any(user: &User) -> laravel::Result<Access> {
        allowed(user, "view reservations").await
    }

    pub async fn view(user: &User, reservation: &Reservation) -> laravel::Result<Access> {
        let vehicle = Vehicle::find_or_fail(reservation.vehicle_id).await?;

        at_location(user, vehicle.location_id, "view reservations").await
    }
}
