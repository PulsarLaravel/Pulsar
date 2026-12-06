use laravel::auth::Access;
use laravel::db::Builder;
use laravel::model::MorphType;
use laravel::time::Dates;
use panel::{Field, Resource};

use super::locations::company_location_ids;
use super::{DriversResource, VehiclesResource};
use crate::models::{Driver, Unavailability, User, Vehicle};
use crate::policies::UnavailabilityPolicy;

pub struct UnavailabilitiesResource;

impl Resource for UnavailabilitiesResource {
    type Model = Unavailability;
    type User = User;

    const KEY: &'static str = "unavailabilities";
    const LABEL: &'static str = "Unavailabilities";
    const GROUP: Option<&'static str> = Some("Fleet");
    const ICON: Option<&'static str> = Some("calendar-x");
    const NAME: &'static str = "Unavailability";

    fn fields() -> Vec<Field<Unavailability, User>> {
        vec![
            Field::morph_to(
                "Applies to",
                Unavailability::unavailable_type,
                Unavailability::unavailable_id,
            )
            .type_of::<VehiclesResource>("vehicle")
            .type_of::<DriversResource>("driver"),
            Field::badge("Reason", Unavailability::reason).map([
                ("maintenance", "warning"),
                ("cleaning", "warning"),
                ("vacation", "info"),
                ("sick", "danger"),
                ("other", "neutral"),
            ]),
            Field::datetime("Starts", Unavailability::starts_at).filterable(),
            Field::datetime("Ends", Unavailability::ends_at),
            Field::text("Notes", Unavailability::notes).hide_from_index(),
        ]
    }

    fn query() -> Builder<Unavailability> {
        Unavailability::query()
    }

    fn record_id(unavailability: &Unavailability) -> u64 {
        unavailability.id
    }

    fn title(unavailability: &Unavailability) -> String {
        let mut reason = unavailability.reason.chars();
        let capitalized: String = reason
            .next()
            .map(|first| first.to_uppercase().chain(reason).collect())
            .unwrap_or_default();

        format!("{capitalized} {}", unavailability.starts_at.format("%Y-%m-%d"))
    }

    async fn scope(_user: &User, query: Builder<Unavailability>) -> laravel::Result<Builder<Unavailability>> {
        let Some(locations) = company_location_ids().await? else {
            return Ok(query);
        };
        let vehicles: Vec<u64> = Vehicle::query()
            .filter(Vehicle::location_id.is_in(locations.clone()))
            .get()
            .await?
            .iter()
            .map(|vehicle| vehicle.id)
            .collect();
        let drivers: Vec<u64> = Driver::query()
            .filter(Driver::location_id.is_in(locations))
            .get()
            .await?
            .iter()
            .map(|driver| driver.id)
            .collect();
        let at_company = (Unavailability::unavailable_type.eq(MorphType::of::<Vehicle>())
            & Unavailability::unavailable_id.is_in(vehicles))
            | (Unavailability::unavailable_type.eq(MorphType::of::<Driver>())
                & Unavailability::unavailable_id.is_in(drivers));

        Ok(query.filter(at_company))
    }

    async fn view_any(user: &User) -> laravel::Result<Access> {
        UnavailabilityPolicy::view_any(user).await
    }

    async fn create(_user: &User) -> laravel::Result<Access> {
        Ok(Access::deny("Unavailabilities are read-only."))
    }

    async fn view(user: &User, unavailability: &Unavailability) -> laravel::Result<Access> {
        UnavailabilityPolicy::view(user, unavailability).await
    }

    async fn update(_user: &User, _unavailability: &Unavailability) -> laravel::Result<Access> {
        Ok(Access::deny("Unavailabilities are read-only."))
    }

    async fn delete(_user: &User, _unavailability: &Unavailability) -> laravel::Result<Access> {
        Ok(Access::deny("Unavailabilities are read-only."))
    }
}
