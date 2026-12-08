use laravel::auth::Access;
use laravel::db::{self, Builder, col};
use laravel::model::MorphType;
use laravel::time::{Dates, ToSpan};
use panel::{Field, Filter, Lens, Order, Resource};

use super::locations::company_location_ids;
use super::{LocationsResource, ReservationsResource, UnavailabilitiesResource};
use crate::models::{Driver, Reservation, Unavailability, User};
use crate::policies::DriverPolicy;

pub struct DriversResource;

impl Resource for DriversResource {
    type Model = Driver;
    type User = User;

    const KEY: &'static str = "drivers";
    const LABEL: &'static str = "Drivers";
    const GROUP: Option<&'static str> = Some("Fleet");
    const ICON: Option<&'static str> = Some("user-round");
    const NAME: &'static str = "Driver";

    fn fields() -> Vec<Field<Driver, User>> {
        vec![
            Field::text("Name", Driver::name).required().max(80).searchable(),
            Field::belongs_to::<LocationsResource>("Location", Driver::location_id)
                .required()
                .filterable()
                .parent(),
            Field::text("Phone", Driver::phone).max(30).hide_from_index(),
            Field::text("Email", Driver::email).max(120).searchable(),
            Field::text("License number", Driver::license_number)
                .required()
                .max(20)
                .unique()
                .searchable()
                .messages([("unique", "That license is already on file for another driver.")]),
            Field::date("License expiry", Driver::license_expiry)
                .required()
                .filterable(),
            Field::decimal("Rating", Driver::rating)
                .places(2)
                .min_decimal("0")
                .max_decimal("5"),
            Field::badge("Status", Driver::status)
                .map([("active", "success"), ("inactive", "neutral")])
                .filterable(),
            Field::datetime("Updated", Driver::updated_at),
            Field::has_many::<ReservationsResource>("Reservations", Reservation::driver_id),
            Field::morph_many::<UnavailabilitiesResource>("Unavailabilities", "unavailable"),
            panel::tags::field::<DriversResource>("Languages", "languages", "languages"),
            panel::activity::field::<super::FleetActivity, Driver>(),
        ]
    }

    fn filters() -> Vec<Filter<Driver, User>> {
        vec![Filter::boolean(
            "unavailable",
            "Unavailable this week",
            unavailable_this_week,
        )]
    }

    fn lenses() -> Vec<Lens<Driver, User>> {
        vec![
            Lens::new(
                "licenses-expiring",
                "Licenses expiring in 60 days",
                licenses_expiring,
            )
            .order_by(vec![Order::asc(Driver::license_expiry)]),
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

    async fn scope(_user: &User, query: Builder<Driver>) -> laravel::Result<Builder<Driver>> {
        let Some(ids) = company_location_ids().await? else {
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

fn unavailable_this_week(_user: &User, query: Builder<Driver>) -> Builder<Driver> {
    let now = laravel::now().timestamp();
    let away = Unavailability::query()
        .filter(Unavailability::unavailable_type.eq(MorphType::of::<Driver>()))
        .filter(col("unavailabilities.unavailable_id").eq(col("drivers.id")))
        .filter(Unavailability::starts_at.lt(now.plus(7.days())))
        .filter(Unavailability::ends_at.gt(now));

    query.filter(db::exists(away))
}

fn licenses_expiring(_user: &User, query: Builder<Driver>) -> Builder<Driver> {
    let today = laravel::time::today();
    let Ok(limit) = today.checked_add(60.days()) else {
        return query;
    };

    query
        .filter(Driver::license_expiry.ge(today))
        .filter(Driver::license_expiry.le(limit))
}
