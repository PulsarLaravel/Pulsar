use laravel::container::Inject;
use panel::permission::{Config, Permissions, names};
use spatie_permission::{Registrar, TeamRole};

use super::{
    CompaniesResource, DriversResource, LocationsResource, ReservationsResource, UnavailabilitiesResource,
    VehiclesResource,
};
use crate::models::User;
use crate::policies::SYSTEM_TEAM;

pub struct FleetPermissions;

impl Permissions for FleetPermissions {
    type User = User;
    type Role = TeamRole;

    fn config() -> Config {
        let mut fleet_manager = Vec::new();
        fleet_manager.extend(names::<VehiclesResource>());
        fleet_manager.extend(names::<CompaniesResource>());
        fleet_manager.extend(names::<DriversResource>());
        fleet_manager.extend(names::<LocationsResource>());
        fleet_manager.extend(names::<ReservationsResource>());
        fleet_manager.extend(names::<UnavailabilitiesResource>());
        fleet_manager.extend(
            [
                "view roles",
                "view permissions",
                "view users",
                "update users",
                "view activity",
                "use find_available_vehicles",
            ]
            .map(String::from),
        );

        Config::new()
            .role("super-admin", Vec::<String>::new())
            .role("fleet-manager", fleet_manager)
    }
}

pub async fn assign_role(user: &User, team: &str, role: &str) -> laravel::Result<()> {
    let registrar: Inject<Registrar<TeamRole>> = laravel::resolve().await?;
    if team == SYSTEM_TEAM {
        registrar.find_or_create_role(role, "web", None).await?;
    }

    registrar.for_model(user)?.for_team(team)?.assign_role(role).await
}
