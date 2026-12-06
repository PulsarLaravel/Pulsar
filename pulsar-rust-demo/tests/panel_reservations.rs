use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Dates, Timestamp, ToSpan};
use serde_json::Value;

use app::models::{Reservation, User, Vehicle};
use app::seeders;

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

async fn page_at(app: &Application, user: &User, path: &str) -> Value {
    let response = app
        .get(path)
        .acting_as(user)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;
    assert_eq!(response.status(), 200, "{path} is not OK");

    serde_json::from_str(&response.text()).expect("a page object")
}

fn row_ids(props: &Value) -> Vec<u64> {
    props["rows"]
        .as_array()
        .expect("rows is a list")
        .iter()
        .filter_map(|row| row["id"].as_u64())
        .collect()
}

async fn reservation_at(
    status: &str,
    starts_at: Timestamp,
    ends_at: Timestamp,
    flight: Option<&str>,
) -> laravel::Result<Reservation> {
    let vehicle = Vehicle::find_or_fail(1).await?;
    create!(Reservation::factory() {
        vehicle: &vehicle,
        starts_at: starts_at,
        ends_at: ends_at,
        status: status,
        flight_number: flight.map(str::to_owned),
    })
    .await
}

fn seeded_overdue(now: Timestamp) -> usize {
    [
        "2026-12-09T15:00:00Z",
        "2026-12-08T15:00:00Z",
        "2026-12-08T15:00:00Z",
        "2026-12-06T15:00:00Z",
    ]
    .iter()
    .filter(|end| end.parse::<Timestamp>().expect("a timestamp") < now)
    .count()
}

#[laravel::test]
async fn coordinator_sees_only_their_companys_reservations(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = user("coordinator@acme.test").await?;

    let page = page_at(&app, &coordinator, "/admin/resources/reservations").await;

    assert_eq!(row_ids(&page["props"]), [20, 18, 14, 13, 9, 7, 2, 1]);
    Ok(())
}

#[laravel::test]
async fn reservations_cant_be_created_edited_or_deleted(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let index = page_at(&app, &admin, "/admin/resources/reservations").await;
    let detail = page_at(&app, &admin, "/admin/resources/reservations/13").await;

    assert_eq!(index["props"]["resource"]["can_create"], false);
    assert_eq!(detail["props"]["record"]["can"]["update"], false);
    assert_eq!(detail["props"]["record"]["can"]["delete"], false);
    let form = app.get("/admin/resources/reservations/new").acting_as(&admin).await;
    assert_eq!(form.status(), 403);
    Ok(())
}

#[laravel::test]
async fn overdue_lens_lists_active_reservations_past_their_end(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let now = laravel::now().timestamp();
    let overdue = reservation_at("active", now.minus(48.hours()), now.minus(1.hour()), None).await?;
    reservation_at("active", now.minus(48.hours()), now.plus(24.hours()), None).await?;
    reservation_at("completed", now.minus(48.hours()), now.minus(2.hours()), None).await?;

    let page = page_at(&app, &admin, "/admin/resources/reservations/lenses/overdue").await;

    let ids = row_ids(&page["props"]);
    assert!(ids.contains(&overdue.id), "{ids:?} lacks {}", overdue.id);
    assert_eq!(ids.len(), 1 + seeded_overdue(now), "{ids:?}");
    Ok(())
}

#[laravel::test]
async fn airport_pickups_lens_lists_soon_flights(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let now = laravel::now().timestamp();
    let soon = reservation_at("pending", now.plus(3.hours()), now.plus(27.hours()), Some("UA 9")).await?;
    let later = reservation_at("pending", now.plus(72.hours()), now.plus(96.hours()), Some("UA 10")).await?;
    let grounded = reservation_at("pending", now.plus(2.hours()), now.plus(26.hours()), None).await?;

    let page = page_at(&app, &admin, "/admin/resources/reservations/lenses/airport-pickups").await;

    let ids = row_ids(&page["props"]);
    assert!(ids.contains(&soon.id), "{ids:?} lacks {}", soon.id);
    assert!(!ids.contains(&later.id) && !ids.contains(&grounded.id), "{ids:?}");
    Ok(())
}
