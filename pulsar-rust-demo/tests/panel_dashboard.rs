use laravel::db::Builder;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Dates, Timestamp, ToSpan};
use panel::{Dashboard, Metric, Period};
use serde_json::{Value, json};

use app::admin::{ReservationsResource, VehiclesResource};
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

fn metric<'a>(page: &'a Value, key: &str) -> &'a Value {
    page["props"]["metrics"]
        .as_array()
        .expect("metrics is a list")
        .iter()
        .find(|metric| metric["key"] == key)
        .unwrap_or_else(|| panic!("no metric {key}"))
}

fn metric_keys(page: &Value) -> Vec<String> {
    page["props"]["metrics"]
        .as_array()
        .expect("metrics is a list")
        .iter()
        .filter_map(|metric| metric["key"].as_str().map(str::to_owned))
        .collect()
}

async fn reservation_at(status: &str, starts_at: Timestamp, ends_at: Timestamp) -> laravel::Result<Reservation> {
    let vehicle = Vehicle::find_or_fail(1).await?;
    create!(Reservation::factory() {
        vehicle: &vehicle,
        starts_at: starts_at,
        ends_at: ends_at,
        status: status,
    })
    .await
}

async fn no_visits(_user: User, query: Builder<Reservation>, _period: Period) -> laravel::Result<u64> {
    query.count().await
}

fn desk(metric: Metric<User>) -> Dashboard<User> {
    Dashboard::new("desk", "Desk").metric(metric)
}

#[test]
fn dashboard_key_must_be_url_safe() {
    let error = Dashboard::<User>::new("Front Desk", "Front desk")
        .validate()
        .unwrap_err();

    assert_eq!(
        error,
        r#"panel: dashboard key "Front Desk" must start with a lowercase letter and use only lowercase letters, digits and dashes"#
    );
}

#[test]
fn metric_key_must_be_url_safe() {
    let error = desk(Metric::value::<ReservationsResource, _, _>(
        "All Visits",
        "Visits",
        no_visits,
    ))
    .validate()
    .unwrap_err();

    assert_eq!(
        error,
        r#"panel: metric key "All Visits" on dashboard "desk" must start with a lowercase letter and use only lowercase letters, digits and dashes"#
    );
}

#[test]
fn duplicate_metric_keys_fail_boot() {
    let error = desk(Metric::value::<ReservationsResource, _, _>(
        "visits", "Visits", no_visits,
    ))
    .metric(Metric::value::<ReservationsResource, _, _>(
        "visits",
        "Visits again",
        no_visits,
    ))
    .validate()
    .unwrap_err();

    assert_eq!(error, r#"panel: two metrics on dashboard "desk" use the key "visits""#);
}

#[test]
fn duplicate_dashboard_keys_fail_boot() {
    let error = Dashboard::validate_all(&[
        Dashboard::<User>::new("desk", "Desk"),
        Dashboard::<User>::new("desk", "Desk again"),
    ])
    .unwrap_err();

    assert_eq!(error, r#"panel: two dashboards use the key "desk""#);
}

#[test]
fn trend_needs_ranges() {
    let error = desk(Metric::trend::<ReservationsResource, _>(
        "arrivals",
        "Arrivals",
        Reservation::starts_at,
    ))
    .validate()
    .unwrap_err();

    assert_eq!(
        error,
        r#"panel: metric "arrivals" on dashboard "desk" needs at least one range"#
    );
}

#[test]
fn ranges_must_be_between_one_and_a_year() {
    let error = desk(Metric::value::<ReservationsResource, _, _>("visits", "Visits", no_visits).ranges([7, 400]))
        .validate()
        .unwrap_err();

    assert_eq!(
        error,
        r#"panel: metric "visits" on dashboard "desk" has range 400; ranges must be between 1 and 365 days"#
    );
}

#[test]
fn ranges_must_not_repeat() {
    let error = desk(Metric::value::<ReservationsResource, _, _>("visits", "Visits", no_visits).ranges([7, 7]))
        .validate()
        .unwrap_err();

    assert_eq!(error, r#"panel: metric "visits" on dashboard "desk" repeats range 7"#);
}

#[test]
fn partition_needs_a_select_or_badge_field() {
    let error = desk(Metric::partition::<VehiclesResource>("makes", "Makes", "make"))
        .validate()
        .unwrap_err();

    assert_eq!(
        error,
        r#"panel: metric "makes" on dashboard "desk" needs a Select or Badge field, and "make" isn't one"#
    );
}

#[test]
fn the_fleet_dashboard_passes() {
    assert_eq!(app::admin::fleet().validate(), Ok(()));
}

#[laravel::test]
async fn home_shows_the_fleet_overview(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let page = page_at(&app, &admin, "/admin").await;

    assert_eq!(
        page["props"]["dashboard"],
        json!({ "key": "fleet", "label": "Fleet overview" })
    );
    assert_eq!(
        metric_keys(&page),
        [
            "vehicles-out",
            "completed",
            "reservations-per-day",
            "vehicles-by-status",
            "vehicles-by-fuel",
            "utilization"
        ]
    );
    Ok(())
}

#[laravel::test]
async fn vehicles_out_counts_active_reservations_today(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let before = metric(&page_at(&app, &admin, "/admin").await, "vehicles-out")["value"]
        .as_u64()
        .unwrap_or_default();
    let now = laravel::now().timestamp();
    reservation_at("active", now.minus(1.hour()), now.plus(1.hour())).await?;
    reservation_at("pending", now.minus(1.hour()), now.plus(1.hour())).await?;

    let page = page_at(&app, &admin, "/admin").await;
    let after = metric(&page, "vehicles-out");

    assert_eq!(after["value"], json!(before + 1));
    assert_eq!(after["previous"], Value::Null);
    assert_eq!(after["range"], Value::Null);
    Ok(())
}

#[laravel::test]
async fn completed_compares_with_the_previous_period(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let path = "/admin?range_completed=7";
    let before = metric(&page_at(&app, &admin, path).await, "completed").clone();
    let now = laravel::now().timestamp();
    reservation_at("completed", now.minus(96.hours()), now.minus(48.hours())).await?;
    reservation_at("completed", now.minus(96.hours()), now.minus(48.hours())).await?;
    reservation_at("completed", now.minus(288.hours()), now.minus(240.hours())).await?;

    let page = page_at(&app, &admin, path).await;
    let after = metric(&page, "completed");

    assert_eq!(after["value"], json!(before["value"].as_u64().unwrap_or_default() + 2));
    assert_eq!(
        after["previous"],
        json!(before["previous"].as_u64().unwrap_or_default() + 1)
    );
    assert_eq!(after["range"], json!(7));
    Ok(())
}

#[laravel::test]
async fn trend_has_one_point_per_day_ending_today(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let path = "/admin?range_reservations-per-day=14";
    let before = metric(&page_at(&app, &admin, path).await, "reservations-per-day").clone();
    let now = laravel::now().timestamp();
    reservation_at("pending", now, now.plus(1.hour())).await?;

    let page = page_at(&app, &admin, path).await;
    let after = metric(&page, "reservations-per-day");

    let points = after["points"].as_array().expect("points is a list");
    let today = now.format("%Y-%m-%d").to_string();
    assert_eq!(points.len(), 14);
    assert_eq!(points[13]["date"], json!(today));
    assert_eq!(
        points[13]["value"],
        json!(before["points"][13]["value"].as_u64().unwrap_or_default() + 1)
    );
    assert_eq!(after["total"], json!(before["total"].as_u64().unwrap_or_default() + 1));
    Ok(())
}

#[laravel::test]
async fn bogus_range_falls_back_to_the_first(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    for value in ["999", "abc"] {
        let page = page_at(&app, &admin, &format!("/admin?range_completed={value}")).await;
        assert_eq!(metric(&page, "completed")["range"], json!(7), "range_completed={value}");
    }
    Ok(())
}

#[laravel::test]
async fn partition_counts_only_the_coordinators_vehicles(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = user("coordinator@acme.test").await?;

    let page = page_at(&app, &coordinator, "/admin").await;

    assert_eq!(
        metric(&page, "vehicles-by-status")["slices"],
        json!([
            { "value": "available", "label": "Available", "count": 3 },
            { "value": "maintenance", "label": "Maintenance", "count": 1 },
            { "value": "out", "label": "Out", "count": 1 },
        ])
    );
    Ok(())
}

#[laravel::test]
async fn utilization_is_per_location_in_scope(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = user("coordinator@acme.test").await?;

    let page = page_at(&app, &coordinator, "/admin").await;

    let bars = metric(&page, "utilization")["bars"]
        .as_array()
        .expect("bars is a list")
        .clone();
    let labels: Vec<&str> = bars.iter().filter_map(|bar| bar["label"].as_str()).collect();
    let vehicles: u64 = bars.iter().filter_map(|bar| bar["target"].as_u64()).sum();
    assert_eq!(labels, ["Acme JFK Garage", "Acme Loop Garage", "Acme O'Hare Garage"]);
    assert_eq!(vehicles, 5);
    Ok(())
}

#[laravel::test]
async fn named_dashboard_renders(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let page = page_at(&app, &admin, "/admin/dashboards/fleet").await;

    assert_eq!(page["props"]["dashboard"]["key"], json!("fleet"));
    assert_eq!(
        page["props"]["dashboards"],
        json!([{ "key": "fleet", "label": "Fleet overview", "href": "/admin/dashboards/fleet" }])
    );
    Ok(())
}

#[laravel::test]
async fn unknown_dashboard_is_not_found(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let response = app.get("/admin/dashboards/nope").acting_as(&admin).await;

    assert_eq!(response.status(), 404);
    Ok(())
}

fn app_letting_everyone_in() -> Application {
    app::testing::configure_with(app::panel().gate(|_user: &User| true).dashboard(app::admin::fleet())).create()
}

fn app_without_dashboards() -> Application {
    app::testing::configure_with(app::panel()).create()
}

#[laravel::test(app = app_letting_everyone_in)]
async fn metrics_hide_when_the_resource_is_denied(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let executive = user("jane@acme.test").await?;

    let page = page_at(&app, &executive, "/admin").await;

    assert_eq!(page["props"]["metrics"], json!([]));
    Ok(())
}

#[laravel::test(app = app_without_dashboards)]
async fn panel_without_dashboards_renders_null(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let page = page_at(&app, &admin, "/admin").await;

    assert_eq!(page["props"]["dashboard"], Value::Null);
    assert_eq!(page["props"]["dashboards"], json!([]));
    assert_eq!(page["props"]["metrics"], json!([]));
    Ok(())
}

/// The demo's reservations, with a scope that joins reservations to
/// themselves, so every column name is on two tables and only a qualified
/// column reads.
struct JoinedReservations;

impl panel::Resource for JoinedReservations {
    type Model = Reservation;
    type User = User;

    const KEY: &'static str = "joined-reservations";
    const LABEL: &'static str = ReservationsResource::LABEL;
    const NAME: &'static str = ReservationsResource::NAME;

    fn fields() -> Vec<panel::Field<Reservation, User>> {
        ReservationsResource::fields()
    }

    fn query() -> Builder<Reservation> {
        ReservationsResource::query()
    }

    fn record_id(reservation: &Reservation) -> u64 {
        ReservationsResource::record_id(reservation)
    }

    async fn scope(user: &User, query: Builder<Reservation>) -> laravel::Result<Builder<Reservation>> {
        Ok(ReservationsResource::scope(user, query).await?.join(
            "reservations as twins",
            laravel::db::col("twins.id").eq(laravel::db::col("reservations.id")),
        ))
    }

    async fn view_any(user: &User) -> laravel::Result<laravel::auth::Access> {
        ReservationsResource::view_any(user).await
    }

    async fn create(user: &User) -> laravel::Result<laravel::auth::Access> {
        ReservationsResource::create(user).await
    }

    async fn view(user: &User, reservation: &Reservation) -> laravel::Result<laravel::auth::Access> {
        ReservationsResource::view(user, reservation).await
    }

    async fn update(user: &User, reservation: &Reservation) -> laravel::Result<laravel::auth::Access> {
        ReservationsResource::update(user, reservation).await
    }

    async fn delete(user: &User, reservation: &Reservation) -> laravel::Result<laravel::auth::Access> {
        ReservationsResource::delete(user, reservation).await
    }
}

fn app_with_a_joined_trend() -> Application {
    app::testing::configure_with(
        app::panel().dashboard(desk(
            Metric::trend::<JoinedReservations, _>("joined-per-day", "Reservations per day", Reservation::starts_at)
                .ranges([14]),
        )),
    )
    .create()
}

#[laravel::test(app = app_with_a_joined_trend)]
async fn a_trend_qualifies_its_column_under_a_joining_scope(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let now = laravel::now().timestamp();
    reservation_at("pending", now, now.plus(1.hour())).await?;

    let response = app
        .get("/admin/dashboards/desk")
        .acting_as(&admin)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;
    assert_eq!(response.status(), 200, "{}", response.text());
    let page: Value = serde_json::from_str(&response.text()).expect("a page object");

    let trend = metric(&page, "joined-per-day");
    let points = trend["points"].as_array().expect("points is a list");
    assert_eq!(points.len(), 14);
    assert!(
        points[13]["value"].as_u64().unwrap_or_default() >= 1,
        "today's reservation counts: {trend}"
    );
    Ok(())
}
