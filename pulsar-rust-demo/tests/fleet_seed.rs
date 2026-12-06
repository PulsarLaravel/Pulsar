use laravel::testing::prelude::*;
use laravel::time::Timestamp;

use app::models::{Company, Driver, Location, Reservation, Unavailability, User, Vehicle};
use app::seeders;
use spatie_permission::{Registrar, TeamRole};

#[laravel::test]
async fn fleet_seed_shape(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    assert_eq!(Company::query().count().await?, 3);
    assert_eq!(Location::query().count().await?, 8);
    assert_eq!(Vehicle::query().count().await?, 12);
    assert_eq!(Driver::query().count().await?, 6);
    assert_eq!(User::query().count().await?, 11);
    assert_eq!(laravel::db::table("model_has_roles").count().await?, 3);
    assert_eq!(Reservation::query().count().await?, 20);
    assert_eq!(Unavailability::query().count().await?, 5);

    let vehicle = Vehicle::find_or_fail(1).await?;
    assert_eq!(vehicle.vin, "WDDUG8FB1LA000001");
    assert_eq!(vehicle.license_plate, "FLT-0001");

    let admin = User::query()
        .filter(User::email.eq("admin@fleet.test"))
        .first_or_fail()
        .await?;
    let registrar: laravel::container::Inject<Registrar<TeamRole>> = laravel::resolve().await?;
    assert!(
        registrar
            .for_model(&admin)?
            .for_team("0")?
            .has_role("super-admin")
            .await?
    );
    assert_eq!(admin.company_id, None);

    let seed_now: Timestamp = "2026-12-07T09:00:00Z".parse().expect("valid timestamp");
    let overdue = Reservation::query()
        .filter(Reservation::status.eq("active") & Reservation::ends_at.lt(seed_now))
        .count()
        .await?;
    assert_eq!(overdue, 1);
    Ok(())
}
