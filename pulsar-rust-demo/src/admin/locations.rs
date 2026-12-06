use laravel::auth::Access;
use laravel::db::{Builder, Values};
use panel::{Field, Resource};

use super::{CompaniesResource, DriversResource, VehiclesResource};
use crate::models::{Driver, Location, User, Vehicle};
use crate::policies::{LocationPolicy, team_company};

pub struct LocationsResource;

impl Resource for LocationsResource {
    type Model = Location;
    type User = User;

    const KEY: &'static str = "locations";
    const LABEL: &'static str = "Locations";
    const GROUP: Option<&'static str> = Some("Fleet");
    const ICON: Option<&'static str> = Some("map-pin");
    const NAME: &'static str = "Location";

    fn fields() -> Vec<Field<Location, User>> {
        vec![
            Field::text("Name", Location::name).required().max(120).searchable(),
            Field::belongs_to::<CompaniesResource>("Company", Location::company_id)
                .required()
                .parent(),
            Field::text("Address", Location::address)
                .required()
                .max(200)
                .hide_from_index(),
            Field::text("City", Location::city).required().max(80).searchable(),
            Field::text("Timezone", Location::timezone)
                .required()
                .max(64)
                .hide_from_index()
                .rule(known_timezone),
            Field::text("Phone", Location::phone).max(30).hide_from_index(),
            panel::translatable::markdown("Pickup instructions", Location::pickup_instructions)
                .locales(["en", "fr"])
                .max(500),
            Field::text_input("Opening hours", "opening_hours")
                .hide_from_index()
                .computed_with(|_, location: Location| async move { crate::fleet::hours_summary(&location) }),
            Field::datetime("Updated", Location::updated_at),
            Field::has_many::<VehiclesResource>("Vehicles", Vehicle::location_id),
            Field::has_many::<DriversResource>("Drivers", Driver::location_id),
            panel::activity::field::<super::FleetActivity, Location>(),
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

    async fn scope(_user: &User, query: Builder<Location>) -> laravel::Result<Builder<Location>> {
        let Some(company_id) = team_company() else {
            return Ok(query);
        };

        Ok(query.filter(Location::company_id.eq(company_id)))
    }

    async fn defaults(_user: &User, values: Values) -> laravel::Result<Values> {
        Ok(values.set("opening_hours", "{}"))
    }

    async fn view_any(user: &User) -> laravel::Result<Access> {
        LocationPolicy::view_any(user).await
    }

    async fn create(user: &User) -> laravel::Result<Access> {
        LocationPolicy::create(user).await
    }

    async fn view(user: &User, location: &Location) -> laravel::Result<Access> {
        LocationPolicy::view(user, location).await
    }

    async fn update(user: &User, location: &Location) -> laravel::Result<Access> {
        LocationPolicy::update(user, location).await
    }

    async fn delete(user: &User, location: &Location) -> laravel::Result<Access> {
        LocationPolicy::delete(user, location).await
    }
}

pub async fn company_location_ids() -> laravel::Result<Option<Vec<u64>>> {
    let Some(company_id) = team_company() else {
        return Ok(None);
    };
    let locations = Location::query()
        .filter(Location::company_id.eq(company_id))
        .get()
        .await?;

    Ok(Some(locations.iter().map(|location| location.id).collect()))
}

fn known_timezone(value: &serde_json::Value) -> Option<String> {
    let name = value.as_str().unwrap_or_default();
    let known = laravel::time::tz::TimeZone::get(name).is_ok() && !name.is_empty();

    (!known).then(|| "The timezone field must be a valid timezone.".to_owned())
}
