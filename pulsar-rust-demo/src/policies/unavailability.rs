use laravel::auth::Access;

use super::{allowed, at_location};
use crate::models::{Driver, Unavailability, User, Vehicle};

pub struct UnavailabilityPolicy;

impl UnavailabilityPolicy {
    pub async fn view_any(user: &User) -> laravel::Result<Access> {
        allowed(user, "view unavailabilities").await
    }

    pub async fn view(user: &User, unavailability: &Unavailability) -> laravel::Result<Access> {
        let location_id = if unavailability.unavailable_type.is::<Driver>() {
            Driver::find_or_fail(unavailability.unavailable_id).await?.location_id
        } else {
            Vehicle::find_or_fail(unavailability.unavailable_id).await?.location_id
        };

        at_location(user, location_id, "view unavailabilities").await
    }
}
