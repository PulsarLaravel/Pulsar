use laravel::auth::Access;
use laravel::db::Builder;
use panel::{Field, Resource};

use super::{CarsResource, CompaniesResource, DriversResource};
use crate::models::{Car, Driver, Location, User};
use crate::policies::{CompanyPolicy, LocationPolicy};

pub struct LocationsResource;

impl Resource for LocationsResource {
    type Model = Location;
    type User = User;

    const KEY: &'static str = "locations";
    const LABEL: &'static str = "Locations";
    const NAME: &'static str = "Location";

    fn fields() -> Vec<Field<Location, User>> {
        vec![
            Field::text("Name", Location::name).required().max(120).searchable(),
            Field::belongs_to::<CompaniesResource>("Company", Location::company_id).required(),
            Field::text("Address", Location::address)
                .required()
                .max(200)
                .hide_from_index(),
            Field::text("City", Location::city).required().max(80).searchable(),
            Field::text("Timezone", Location::timezone)
                .required()
                .max(64)
                .hide_from_index(),
            Field::text("Phone", Location::phone).max(30).hide_from_index(),
            Field::datetime("Updated", Location::updated_at),
            Field::has_many::<CarsResource>("Cars", Car::location_id),
            Field::has_many::<DriversResource>("Drivers", Driver::location_id),
        ]
    }

    fn query() -> Builder<Location> {
        Location::query()
    }

    fn record_id(location: &Location) -> u64 {
        location.id
    }

    fn title(location: &Location) -> String {
        location.name.clone()
    }

    async fn scope(user: &User, query: Builder<Location>) -> laravel::Result<Builder<Location>> {
        let Some(company_id) = user.company_id else {
            return Ok(query);
        };

        Ok(query.filter(Location::company_id.eq(company_id)))
    }

    async fn view_any(user: &User) -> laravel::Result<Access> {
        Ok(Access::from(user.is_admin))
    }

    async fn create(user: &User) -> laravel::Result<Access> {
        Ok(Access::from(CompanyPolicy::super_admin(user)))
    }

    async fn view(user: &User, location: &Location) -> laravel::Result<Access> {
        Ok(CompanyPolicy::manages(user, location.company_id))
    }

    async fn update(user: &User, location: &Location) -> laravel::Result<Access> {
        Ok(CompanyPolicy::manages(user, location.company_id))
    }

    async fn delete(user: &User, location: &Location) -> laravel::Result<Access> {
        LocationPolicy::delete(user, location.id, location.company_id).await
    }
}

/// The ids of the locations a company admin may work with; `None` for a super admin, who sees all of them.
pub async fn company_location_ids(user: &User) -> laravel::Result<Option<Vec<u64>>> {
    let Some(company_id) = user.company_id else {
        return Ok(None);
    };
    let locations = Location::query()
        .filter(Location::company_id.eq(company_id))
        .get()
        .await?;

    Ok(Some(locations.iter().map(|location| location.id).collect()))
}
