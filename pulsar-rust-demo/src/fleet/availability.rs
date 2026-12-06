use laravel::model::MorphType;
use laravel::time::Timestamp;
use spatie_period::{Boundaries, Period, Precision};

use crate::models::{Driver, Reservation, Unavailability, Vehicle};

const BLOCKING_STATUSES: [&str; 2] = ["pending", "active"];

pub async fn vehicle_available(
    vehicle_id: u64,
    starts: Timestamp,
    ends: Timestamp,
    ignore_reservation_id: u64,
) -> laravel::Result<bool> {
    let reservations = Reservation::query()
        .filter(
            Reservation::vehicle_id.eq(vehicle_id)
                & Reservation::status.is_in(BLOCKING_STATUSES)
                & Reservation::id.ne(ignore_reservation_id)
                & Reservation::starts_at.lt(ends)
                & Reservation::ends_at.gt(starts),
        )
        .get()
        .await?;
    let unavailabilities = Unavailability::query()
        .filter(
            Unavailability::unavailable_type.eq(MorphType::of::<Vehicle>())
                & Unavailability::unavailable_id.eq(vehicle_id)
                & Unavailability::starts_at.lt(ends)
                & Unavailability::ends_at.gt(starts),
        )
        .get()
        .await?;

    free(starts, ends, &reservations, &unavailabilities)
}

pub async fn driver_available(
    driver_id: u64,
    starts: Timestamp,
    ends: Timestamp,
    ignore_reservation_id: u64,
) -> laravel::Result<bool> {
    let reservations = Reservation::query()
        .filter(
            Reservation::driver_id.eq(Some(driver_id))
                & Reservation::status.is_in(BLOCKING_STATUSES)
                & Reservation::id.ne(ignore_reservation_id)
                & Reservation::starts_at.lt(ends)
                & Reservation::ends_at.gt(starts),
        )
        .get()
        .await?;
    let unavailabilities = Unavailability::query()
        .filter(
            Unavailability::unavailable_type.eq(MorphType::of::<Driver>())
                & Unavailability::unavailable_id.eq(driver_id)
                & Unavailability::starts_at.lt(ends)
                & Unavailability::ends_at.gt(starts),
        )
        .get()
        .await?;

    free(starts, ends, &reservations, &unavailabilities)
}

fn free(
    starts: Timestamp,
    ends: Timestamp,
    reservations: &[Reservation],
    unavailabilities: &[Unavailability],
) -> laravel::Result<bool> {
    let requested = half_open(starts, ends)?;
    let busy = reservations
        .iter()
        .map(|reservation| (reservation.starts_at, reservation.ends_at))
        .chain(
            unavailabilities
                .iter()
                .map(|unavailability| (unavailability.starts_at, unavailability.ends_at)),
        );

    for (busy_starts, busy_ends) in busy {
        if requested.overlaps_with(&half_open(busy_starts, busy_ends)?)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn half_open(starts: Timestamp, ends: Timestamp) -> laravel::Result<Period> {
    Ok(Period::with_options(
        starts,
        ends,
        Precision::Second,
        Boundaries::ExcludeEnd,
    )?)
}
