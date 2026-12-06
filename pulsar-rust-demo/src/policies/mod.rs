mod company;
mod driver;
mod reservation;
mod unavailability;
mod vehicle;

pub use company::{CompanyPolicy, LocationPolicy};
pub use driver::DriverPolicy;
pub use reservation::ReservationPolicy;
pub use unavailability::UnavailabilityPolicy;
pub use vehicle::VehiclePolicy;

use laravel::auth::Access;

use crate::admin::FleetPermissions;
use crate::models::{Location, User};

pub const SYSTEM_TEAM: &str = "0";

pub fn team_company() -> Option<u64> {
    let team = panel::team_id().unwrap_or_default();
    if team == SYSTEM_TEAM {
        return None;
    }

    Some(team.parse().unwrap_or_default())
}

pub async fn allowed(user: &User, name: &str) -> laravel::Result<Access> {
    panel::permission::access::<FleetPermissions>(user, name).await
}

pub async fn in_system_team(user: &User, name: &str) -> laravel::Result<Access> {
    if team_company().is_some() {
        return Ok(Access::deny("Switch to All companies to do this."));
    }

    allowed(user, name).await
}

pub async fn of_company(user: &User, company_id: u64, name: &str) -> laravel::Result<Access> {
    if team_company().is_some_and(|company| company != company_id) {
        return Ok(Access::deny_as_not_found());
    }

    allowed(user, name).await
}

pub async fn at_location(user: &User, location_id: u64, name: &str) -> laravel::Result<Access> {
    if team_company().is_none() {
        return allowed(user, name).await;
    }
    let location = Location::find_or_fail(location_id).await?;

    of_company(user, location.company_id, name).await
}
