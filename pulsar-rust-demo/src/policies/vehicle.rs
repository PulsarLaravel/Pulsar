use laravel::auth::Access;

use super::{allowed, at_location};
use crate::models::{Reservation, User, Vehicle};

pub struct VehiclePolicy;

impl VehiclePolicy {
    pub async fn view_any(user: &User) -> laravel::Result<Access> {
        allowed(user, "view vehicles").await
    }

    pub async fn create(user: &User) -> laravel::Result<Access> {
        allowed(user, "create vehicles").await
    }

    pub async fn view(user: &User, vehicle: &Vehicle) -> laravel::Result<Access> {
        at_location(user, vehicle.location_id, "view vehicles").await
    }

    pub async fn update(user: &User, vehicle: &Vehicle) -> laravel::Result<Access> {
        at_location(user, vehicle.location_id, "update vehicles").await
    }

    pub async fn delete(user: &User, vehicle: &Vehicle) -> laravel::Result<Access> {
        let access = at_location(user, vehicle.location_id, "delete vehicles").await?;
        if !access.allowed() {
            return Ok(access);
        }
        let reserved = Reservation::query()
            .filter(Reservation::vehicle_id.eq(vehicle.id))
            .exists()
            .await?;
        if reserved {
            return Ok(Access::deny("This vehicle has reservations and can't be deleted."));
        }

        Ok(Access::allow())
    }
}
