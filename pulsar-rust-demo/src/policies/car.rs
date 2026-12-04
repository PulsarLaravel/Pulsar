use laravel::auth::{Access, policy};

use crate::models::{Car, Location, Reservation, User};

pub struct CarPolicy;

#[policy]
impl CarPolicy {
    fn before(user: &User) -> Option<bool> {
        (user.is_admin && user.company_id.is_none()).then_some(true)
    }

    pub async fn view(user: &User, car: &Car) -> laravel::Result<Access> {
        Self::access(user, car).await
    }

    pub async fn update(user: &User, car: &Car) -> laravel::Result<Access> {
        Self::access(user, car).await
    }
}

impl CarPolicy {
    pub async fn view_any(user: &User) -> laravel::Result<Access> {
        Ok(Access::from(user.is_admin))
    }

    pub async fn create(user: &User) -> laravel::Result<Access> {
        Ok(Access::from(user.is_admin))
    }

    pub async fn delete(user: &User, car: &Car) -> laravel::Result<Access> {
        if !Self::super_admin(user) && !Self::manages(user, car).await? {
            return Ok(Access::deny_as_not_found());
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

    fn super_admin(user: &User) -> bool {
        user.is_admin && user.company_id.is_none()
    }

    pub async fn manages(user: &User, car: &Car) -> laravel::Result<bool> {
        if !user.is_admin {
            return Ok(false);
        }
        let location = Location::find_or_fail(car.location_id).await?;

        Ok(user.company_id == Some(location.company_id))
    }

    async fn access(user: &User, car: &Car) -> laravel::Result<Access> {
        if Self::manages(user, car).await? {
            return Ok(Access::allow());
        }

        Ok(Access::deny_as_not_found())
    }
}
