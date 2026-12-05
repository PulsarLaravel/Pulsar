use laravel::auth::Access;

use crate::models::{Car, Driver, User};

pub struct CompanyPolicy;

impl CompanyPolicy {
    pub fn super_admin(user: &User) -> bool {
        user.is_admin && user.company_id.is_none()
    }

    pub fn manages(user: &User, company_id: u64) -> Access {
        if Self::super_admin(user) || (user.is_admin && user.company_id == Some(company_id)) {
            return Access::allow();
        }

        Access::deny_as_not_found()
    }
}

pub struct LocationPolicy;

impl LocationPolicy {
    pub async fn delete(user: &User, location_id: u64, company_id: u64) -> laravel::Result<Access> {
        let access = CompanyPolicy::manages(user, company_id);
        if !access.allowed() {
            return Ok(access);
        }
        let stocked = Car::query().filter(Car::location_id.eq(location_id)).exists().await?;
        let staffed = Driver::query()
            .filter(Driver::location_id.eq(location_id))
            .exists()
            .await?;
        if stocked || staffed {
            return Ok(Access::deny(
                "This location still has cars or drivers and can't be deleted.",
            ));
        }

        Ok(Access::allow())
    }
}
