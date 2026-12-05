mod car;
mod company;
mod driver;
mod reservation;
mod unavailability;

pub use car::CarPolicy;
pub use company::{CompanyPolicy, LocationPolicy};
pub use driver::DriverPolicy;
pub use reservation::ReservationPolicy;
pub use unavailability::UnavailabilityPolicy;

use crate::models::{Location, User};

/// Company admins manage what is stored at their company's locations.
async fn manages_location(user: &User, location_id: u64) -> laravel::Result<bool> {
    if !user.is_admin {
        return Ok(false);
    }
    let location = Location::find_or_fail(location_id).await?;

    Ok(user.company_id == Some(location.company_id))
}
