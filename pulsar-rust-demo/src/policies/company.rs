use laravel::auth::Access;

use super::{allowed, in_system_team, of_company};
use crate::models::{Company, Driver, Location, User, Vehicle};

pub struct CompanyPolicy;

impl CompanyPolicy {
    pub async fn view_any(user: &User) -> laravel::Result<Access> {
        allowed(user, "view companies").await
    }

    pub async fn create(user: &User) -> laravel::Result<Access> {
        in_system_team(user, "create companies").await
    }

    pub async fn view(user: &User, company: &Company) -> laravel::Result<Access> {
        of_company(user, company.id, "view companies").await
    }

    pub async fn update(user: &User, company: &Company) -> laravel::Result<Access> {
        of_company(user, company.id, "update companies").await
    }

    pub async fn delete(user: &User) -> laravel::Result<Access> {
        in_system_team(user, "delete companies").await
    }
}

pub struct LocationPolicy;

impl LocationPolicy {
    pub async fn view_any(user: &User) -> laravel::Result<Access> {
        allowed(user, "view locations").await
    }

    pub async fn create(user: &User) -> laravel::Result<Access> {
        in_system_team(user, "create locations").await
    }

    pub async fn view(user: &User, location: &Location) -> laravel::Result<Access> {
        of_company(user, location.company_id, "view locations").await
    }

    pub async fn update(user: &User, location: &Location) -> laravel::Result<Access> {
        of_company(user, location.company_id, "update locations").await
    }

    pub async fn delete(user: &User, location: &Location) -> laravel::Result<Access> {
        let access = of_company(user, location.company_id, "delete locations").await?;
        if !access.allowed() {
            return Ok(access);
        }
        let stocked = Vehicle::query()
            .filter(Vehicle::location_id.eq(location.id))
            .exists()
            .await?;
        let staffed = Driver::query()
            .filter(Driver::location_id.eq(location.id))
            .exists()
            .await?;
        if stocked || staffed {
            return Ok(Access::deny(
                "This location still has vehicles or drivers and can't be deleted.",
            ));
        }

        Ok(Access::allow())
    }
}
