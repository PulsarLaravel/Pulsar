use laravel::testing::prelude::*;
use laravel::time::Timestamp;

use app::models::{Car, Company, Driver, Location, Reservation, Unavailability, User};
use app::seeders;

#[laravel::test]
async fn fleet_seed_shape(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    assert_eq!(Company::query().count().await?, 3);
    assert_eq!(Location::query().count().await?, 8);
    assert_eq!(Car::query().count().await?, 12);
    assert_eq!(Driver::query().count().await?, 6);
    assert_eq!(User::query().filter(User::is_admin.eq(false)).count().await?, 9);
    assert_eq!(User::query().filter(User::is_admin.eq(true)).count().await?, 2);
    assert_eq!(Reservation::query().count().await?, 20);
    assert_eq!(Unavailability::query().count().await?, 5);

    let car = Car::find_or_fail(1).await?;
    assert_eq!(car.vin, "WDDUG8FB1LA000001");
    assert_eq!(car.license_plate, "FLT-0001");

    let admin = User::query()
        .filter(User::email.eq("admin@fleet.test"))
        .first_or_fail()
        .await?;
    assert!(admin.is_admin);
    assert_eq!(admin.company_id, None);

    let seed_now: Timestamp = "2026-12-07T09:00:00Z".parse().expect("valid timestamp");
    let overdue = Reservation::query()
        .filter(Reservation::status.eq("active") & Reservation::ends_at.lt(seed_now))
        .count()
        .await?;
    assert_eq!(overdue, 1);
    Ok(())
}
