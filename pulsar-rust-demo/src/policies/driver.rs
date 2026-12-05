use laravel::auth::{Access, policy};

use super::manages_location;
use crate::models::{Driver, Reservation, User};

pub struct DriverPolicy;

#[policy]
impl DriverPolicy {
    fn before(user: &User) -> Option<bool> {
        (user.is_admin && user.company_id.is_none()).then_some(true)
    }

    pub async fn view(user: &User, driver: &Driver) -> laravel::Result<Access> {
        Self::access(user, driver).await
    }

    pub async fn update(user: &User, driver: &Driver) -> laravel::Result<Access> {
        Self::access(user, driver).await
    }
}

impl DriverPolicy {
    pub async fn view_any(user: &User) -> laravel::Result<Access> {
        Ok(Access::from(user.is_admin))
    }

    pub async fn create(user: &User) -> laravel::Result<Access> {
        Ok(Access::from(user.is_admin))
    }

    pub async fn delete(user: &User, driver: &Driver) -> laravel::Result<Access> {
        let super_admin = user.is_admin && user.company_id.is_none();
        if !super_admin && !manages_location(user, driver.location_id).await? {
            return Ok(Access::deny_as_not_found());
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

    async fn access(user: &User, driver: &Driver) -> laravel::Result<Access> {
        if manages_location(user, driver.location_id).await? {
            return Ok(Access::allow());
        }

        Ok(Access::deny_as_not_found())
    }
}
