use laravel::auth::Access;

use super::{allowed, at_location};
use crate::models::{Driver, Reservation, User};

pub struct DriverPolicy;

impl DriverPolicy {
    pub async fn view_any(user: &User) -> laravel::Result<Access> {
        allowed(user, "view drivers").await
    }

    pub async fn create(user: &User) -> laravel::Result<Access> {
        allowed(user, "create drivers").await
    }

    pub async fn view(user: &User, driver: &Driver) -> laravel::Result<Access> {
        at_location(user, driver.location_id, "view drivers").await
    }

    pub async fn update(user: &User, driver: &Driver) -> laravel::Result<Access> {
        at_location(user, driver.location_id, "update drivers").await
    }

    pub async fn delete(user: &User, driver: &Driver) -> laravel::Result<Access> {
        let access = at_location(user, driver.location_id, "delete drivers").await?;
        if !access.allowed() {
            return Ok(access);
        }
        let reserved = Reservation::query()
            .filter(Reservation::driver_id.eq(driver.id))
            .exists()
            .await?;
        if reserved {
            return Ok(Access::deny("This driver has reservations and can't be deleted."));
        }

        Ok(Access::allow())
    }
}
