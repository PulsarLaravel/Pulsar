use laravel::auth::{Access, policy};

use crate::models::{Car, Location, User};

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
