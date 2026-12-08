use laravel::testing::prelude::*;
use laravel::time::SignedDuration;

use app::fleet::{driver_available, vehicle_available};
use app::models::{Company, Reservation, User};
use app::seeders;

#[laravel::test]
async fn showcase_seeds_a_big_fleet_that_follows_the_rules(app: Application) -> laravel::Result<()> {
    app.seed(seeders::showcase).await;

    assert_eq!(Company::query().count().await?, 53);
    assert_eq!(
        User::query()
            .filter(User::email.eq("admin@example.com"))
            .count()
            .await?,
        1
    );
    let reservations = Reservation::query()
        .filter(Reservation::status.ne("cancelled"))
        .order_by("id")
        .get()
        .await?;
    assert!(reservations.len() > 40_000, "{} reservations", reservations.len());

    for reservation in reservations.iter().step_by(10) {
        assert!(
            vehicle_available(
                reservation.vehicle_id,
                reservation.starts_at,
                reservation.ends_at,
                reservation.id
            )
            .await?,
            "vehicle {} is double booked by reservation {}",
            reservation.vehicle_id,
            reservation.id
        );
        let Some(driver) = reservation.driver_id else {
            continue;
        };
        assert!(
            driver_available(driver, reservation.starts_at, reservation.ends_at, reservation.id).await?,
            "driver {driver} is double booked by reservation {}",
            reservation.id
        );
    }
    Ok(())
}

#[laravel::test]
async fn showcase_bookings_are_shifted_to_today(app: Application) -> laravel::Result<()> {
    app.seed(seeders::showcase).await;
    let now = laravel::now().timestamp();
    let day = SignedDuration::from_hours(24);

    let active = Reservation::query()
        .filter(Reservation::status.eq("active"))
        .filter(Reservation::id.gt(20_u64))
        .get()
        .await?;

    assert!(!active.is_empty());
    for reservation in active {
        assert!(
            reservation.starts_at <= now.checked_add(day)?,
            "reservation {} starts {}",
            reservation.id,
            reservation.starts_at
        );
        assert!(
            reservation.ends_at >= now.checked_sub(day)?,
            "reservation {} ends {}",
            reservation.id,
            reservation.ends_at
        );
    }
    Ok(())
}
