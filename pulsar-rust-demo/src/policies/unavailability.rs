use laravel::auth::Access;

use super::manages_location;
use crate::models::{Car, Driver, Unavailability, User};

pub struct UnavailabilityPolicy;

impl UnavailabilityPolicy {
    pub async fn view(user: &User, unavailability: &Unavailability) -> laravel::Result<Access> {
        if user.is_admin && user.company_id.is_none() {
            return Ok(Access::allow());
        }
        let location_id = if unavailability.unavailable_type.is::<Driver>() {
            Driver::find_or_fail(unavailability.unavailable_id).await?.location_id
        } else {
            Car::find_or_fail(unavailability.unavailable_id).await?.location_id
        };
        if manages_location(user, location_id).await? {
            return Ok(Access::allow());
        }

        Ok(Access::deny_as_not_found())
    }
}
