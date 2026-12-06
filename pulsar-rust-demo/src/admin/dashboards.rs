use std::collections::HashSet;

use laravel::db::Builder;
use panel::{Bar, Dashboard, Metric, Period};

use crate::admin::{ReservationsResource, VehiclesResource};
use crate::models::{Location, Reservation, User, Vehicle};

pub fn fleet() -> Dashboard<User> {
    Dashboard::new("fleet", "Fleet overview")
        .icon("layout-dashboard")
        .metric(Metric::value::<ReservationsResource, _, _>(
            "vehicles-out",
            "Vehicles out today",
            vehicles_out,
        ))
        .metric(
            Metric::value::<ReservationsResource, _, _>("completed", "Completed reservations", completed)
                .ranges([7, 30]),
        )
        .metric(
            Metric::trend::<ReservationsResource, _>(
                "reservations-per-day",
                "Reservations per day",
                Reservation::starts_at,
            )
            .ranges([7, 14, 30]),
        )
        .metric(Metric::partition::<VehiclesResource>(
            "vehicles-by-status",
            "Vehicles by status",
            "status",
        ))
        .metric(Metric::partition::<VehiclesResource>(
            "vehicles-by-fuel",
            "Vehicles by fuel type",
            "fuel_type",
        ))
        .metric(Metric::progress::<VehiclesResource, _, _>(
            "utilization",
            "Utilization per location",
            utilization,
        ))
}

async fn vehicles_out(_user: User, query: Builder<Reservation>, period: Period) -> laravel::Result<u64> {
    query
        .filter(Reservation::status.eq("active"))
        .filter(Reservation::starts_at.lt(period.end))
        .filter(Reservation::ends_at.gt(period.start))
        .count()
        .await
}

async fn completed(_user: User, query: Builder<Reservation>, period: Period) -> laravel::Result<u64> {
    query
        .filter(Reservation::status.eq("completed"))
        .filter(Reservation::ends_at.ge(period.start))
        .filter(Reservation::ends_at.lt(period.end))
        .count()
        .await
}

async fn utilization(_user: User, query: Builder<Vehicle>) -> laravel::Result<Vec<Bar>> {
    let vehicles = query.get().await?;
    let location_ids: Vec<u64> = vehicles.iter().map(|vehicle| vehicle.location_id).collect();
    let vehicle_ids: Vec<u64> = vehicles.iter().map(|vehicle| vehicle.id).collect();
    let locations = Location::query()
        .filter(Location::id.is_in(location_ids))
        .order_by(Location::name.asc())
        .get()
        .await?;
    let now = laravel::now().timestamp();
    let busy: HashSet<u64> = Reservation::query()
        .filter(Reservation::status.eq("active"))
        .filter(Reservation::vehicle_id.is_in(vehicle_ids))
        .filter(Reservation::starts_at.lt(now))
        .filter(Reservation::ends_at.gt(now))
        .get()
        .await?
        .iter()
        .map(|reservation| reservation.vehicle_id)
        .collect();

    Ok(locations
        .iter()
        .map(|location| {
            let here: Vec<&Vehicle> = vehicles
                .iter()
                .filter(|vehicle| vehicle.location_id == location.id)
                .collect();
            let out = here.iter().filter(|vehicle| busy.contains(&vehicle.id)).count();

            Bar::new(location.name.clone(), out as u64, here.len() as u64)
        })
        .collect())
}
