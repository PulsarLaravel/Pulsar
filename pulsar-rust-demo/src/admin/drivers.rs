use laravel::auth::Access;
use laravel::db::Builder;
use panel::{Field, Resource};

use super::locations::company_location_ids;
use super::{LocationsResource, UnavailabilitiesResource};
use crate::models::{Driver, User};
use crate::policies::DriverPolicy;

pub struct DriversResource;

impl Resource for DriversResource {
    type Model = Driver;
    type User = User;

    const KEY: &'static str = "drivers";
    const LABEL: &'static str = "Drivers";
    const NAME: &'static str = "Driver";

    fn fields() -> Vec<Field<Driver, User>> {
        vec![
            Field::text("Name", Driver::name).required().max(80).searchable(),
            Field::belongs_to::<LocationsResource>("Location", Driver::location_id).required(),
            Field::text("Phone", Driver::phone).max(30).hide_from_index(),
            Field::text("Email", Driver::email).max(120).searchable(),
            Field::text("License number", Driver::license_number)
                .required()
                .max(20)
                .unique()
                .searchable()
                .messages([("unique", "That license is already on file for another driver.")]),
            Field::date("License expiry", Driver::license_expiry).required(),
            Field::decimal("Rating", Driver::rating)
                .places(2)
                .min_decimal("0")
                .max_decimal("5"),
            Field::badge("Status", Driver::status).map([("active", "success"), ("inactive", "neutral")]),
            Field::datetime("Updated", Driver::updated_at),
            Field::morph_many::<UnavailabilitiesResource>("Unavailabilities", "unavailable"),
        ]
    }

    fn query() -> Builder<Driver> {
        Driver::query()
    }

    fn record_id(driver: &Driver) -> u64 {
        driver.id
    }

    fn title(driver: &Driver) -> String {
        driver.name.clone()
    }

    async fn scope(user: &User, query: Builder<Driver>) -> laravel::Result<Builder<Driver>> {
        let Some(ids) = company_location_ids(user).await? else {
            return Ok(query);
        };

        Ok(query.filter(Driver::location_id.is_in(ids)))
    }

    async fn view_any(user: &User) -> laravel::Result<Access> {
        DriverPolicy::view_any(user).await
    }

    async fn create(user: &User) -> laravel::Result<Access> {
        DriverPolicy::create(user).await
    }

    async fn view(user: &User, driver: &Driver) -> laravel::Result<Access> {
        DriverPolicy::view(user, driver).await
    }

    async fn update(user: &User, driver: &Driver) -> laravel::Result<Access> {
        DriverPolicy::update(user, driver).await
    }

    async fn delete(user: &User, driver: &Driver) -> laravel::Result<Access> {
        DriverPolicy::delete(user, driver).await
    }
}
