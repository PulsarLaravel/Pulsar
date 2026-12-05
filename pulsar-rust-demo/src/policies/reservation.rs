use laravel::auth::Access;

use super::manages_location;
use crate::models::{Car, Reservation, User};

pub struct ReservationPolicy;

impl ReservationPolicy {
    pub async fn view(user: &User, reservation: &Reservation) -> laravel::Result<Access> {
        if user.is_admin && user.company_id.is_none() {
            return Ok(Access::allow());
        }
        let car = Car::find_or_fail(reservation.car_id).await?;
        if manages_location(user, car.location_id).await? {
            return Ok(Access::allow());
        }

        Ok(Access::deny_as_not_found())
    }
}
