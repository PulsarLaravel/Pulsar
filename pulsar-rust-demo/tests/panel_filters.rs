use std::future::Future;
use std::pin::Pin;

use laravel::auth::Access;
use laravel::db::Builder;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};
use panel::{ErasedResource, Field, Filter, Resource, SelectOption};
use serde_json::{Value, json};

use app::models::{Driver, Unavailability, User, Vehicle};
use app::seeders;

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

async fn props_at(app: &Application, user: &User, path: &str) -> Value {
    let response = app
        .get(path)
        .acting_as(user)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;
    assert_eq!(response.status(), 200, "{path} is not OK");
    let page: Value = serde_json::from_str(&response.text()).expect("a page object");

    page["props"].clone()
}

fn row_ids(props: &Value) -> Vec<u64> {
    props["rows"]
        .as_array()
        .expect("rows is a list")
        .iter()
        .filter_map(|row| row["id"].as_u64())
        .collect()
}

fn filter<'a>(props: &'a Value, key: &str) -> &'a Value {
    props["filters"]
        .as_array()
        .expect("filters is a list")
        .iter()
        .find(|filter| filter["key"] == key)
        .unwrap_or_else(|| panic!("no filter {key}"))
}

#[laravel::test]
async fn index_lists_filters(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = user("coordinator@acme.test").await?;

    let props = props_at(&app, &coordinator, "/admin/resources/vehicles").await;

    let keys: Vec<&str> = props["filters"]
        .as_array()
        .expect("filters is a list")
        .iter()
        .filter_map(|filter| filter["key"].as_str())
        .collect();
    assert_eq!(keys, ["location_id", "fuel_type", "status", "available", "feature"]);
    for (key, kind) in [
        ("location_id", "select"),
        ("fuel_type", "select"),
        ("status", "select"),
        ("available", "date_range"),
        ("feature", "select"),
    ] {
        assert_eq!(filter(&props, key)["kind"], kind);
        assert_eq!(filter(&props, key)["value"], Value::Null);
    }
    assert_eq!(
        filter(&props, "status")["options"],
        json!([
            { "value": "available", "label": "Available" },
            { "value": "maintenance", "label": "Maintenance" },
            { "value": "out", "label": "Out" },
        ])
    );
    assert_eq!(
        filter(&props, "location_id")["options"],
        json!([
            { "value": 3, "label": "Acme JFK Garage" },
            { "value": 2, "label": "Acme Loop Garage" },
            { "value": 1, "label": "Acme O'Hare Garage" },
        ])
    );
    assert!(filter(&props, "available").get("options").is_none());
    Ok(())
}

#[laravel::test]
async fn filter_by_status(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let props = props_at(&app, &admin, "/admin/resources/vehicles?filter_status=maintenance").await;

    assert_eq!(row_ids(&props), [4]);
    assert_eq!(filter(&props, "status")["value"], "maintenance");
    Ok(())
}

#[laravel::test]
async fn filter_by_location(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = user("coordinator@acme.test").await?;

    let props = props_at(&app, &coordinator, "/admin/resources/vehicles?filter_location_id=3").await;

    assert_eq!(row_ids(&props), [5, 4]);
    assert_eq!(filter(&props, "location_id")["value"], 3);
    Ok(())
}

#[laravel::test]
async fn filter_by_location_outside_scope_is_ignored(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = user("coordinator@acme.test").await?;

    let props = props_at(&app, &coordinator, "/admin/resources/vehicles?filter_location_id=4").await;

    assert_eq!(row_ids(&props), [5, 4, 3, 2, 1]);
    assert_eq!(filter(&props, "location_id")["value"], Value::Null);
    Ok(())
}

#[laravel::test]
async fn bogus_filter_values_are_ignored(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = user("coordinator@acme.test").await?;

    let props = props_at(
        &app,
        &coordinator,
        "/admin/resources/vehicles?filter_status=bogus&filter_available_from=12/01/2026&filter_available_to=2026-13-40&filter_nope=1&filter_location_id=abc",
    )
    .await;

    assert_eq!(row_ids(&props), [5, 4, 3, 2, 1]);
    for filter in props["filters"].as_array().expect("filters is a list") {
        assert_eq!(filter["value"], Value::Null, "{} applied", filter["key"]);
    }
    Ok(())
}

#[laravel::test]
async fn available_between_excludes_busy_vehicles(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = user("coordinator@acme.test").await?;

    let busy = props_at(
        &app,
        &coordinator,
        "/admin/resources/vehicles?filter_available_from=2026-12-07&filter_available_to=2026-12-08",
    )
    .await;
    assert_eq!(row_ids(&busy), [5, 3]);
    assert_eq!(
        filter(&busy, "available")["value"],
        json!({ "from": "2026-12-07", "to": "2026-12-08" })
    );

    let later = props_at(
        &app,
        &coordinator,
        "/admin/resources/vehicles?filter_available_from=2026-12-20",
    )
    .await;
    assert!(row_ids(&later).contains(&4), "vehicle 4 is free after the 20th");
    assert_eq!(
        filter(&later, "available")["value"],
        json!({ "from": "2026-12-20", "to": null })
    );
    Ok(())
}

#[laravel::test]
async fn date_time_range_includes_whole_to_day(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let props = props_at(
        &app,
        &admin,
        "/admin/resources/unavailabilities?filter_starts_at_from=2026-12-06&filter_starts_at_to=2026-12-07",
    )
    .await;

    assert_eq!(row_ids(&props), [4, 1]);
    Ok(())
}

#[laravel::test]
async fn date_range_on_a_date_column(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let props = props_at(
        &app,
        &admin,
        "/admin/resources/drivers?filter_license_expiry_to=2028-04-30",
    )
    .await;

    assert_eq!(row_ids(&props), [6, 3, 1]);
    Ok(())
}

#[laravel::test]
async fn drivers_unavailable_this_week(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let driver = Driver::find_or_fail(1).await?;
    let tomorrow = laravel::now().plus(1.day()).timestamp();
    let back = tomorrow.plus(48.hours());
    create!(Unavailability::factory() {
        unavailable: &driver,
        starts_at: tomorrow,
        ends_at: back,
        reason: "vacation",
    })
    .await?;

    let props = props_at(&app, &admin, "/admin/resources/drivers?filter_unavailable=1").await;
    let ids = row_ids(&props);
    assert!(ids.contains(&1) && !ids.contains(&3), "rows = {ids:?}");
    assert_eq!(filter(&props, "unavailable")["value"], true);

    let ignored = props_at(&app, &admin, "/admin/resources/drivers?filter_unavailable=yes").await;
    assert_eq!(filter(&ignored, "unavailable")["value"], Value::Null);
    Ok(())
}

#[laravel::test]
async fn filters_combine_with_search(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let props = props_at(
        &app,
        &admin,
        "/admin/resources/vehicles?filter_status=available&search=BMW",
    )
    .await;

    assert_eq!(row_ids(&props), [8]);
    Ok(())
}

#[laravel::test]
async fn filter_totals_count_only_matches(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let props = props_at(&app, &admin, "/admin/resources/vehicles?filter_fuel_type=gas&page=1").await;

    assert_eq!(row_ids(&props), [11, 10, 6, 5, 2, 1]);
    assert_eq!(props["pagination"]["total"], 6);
    Ok(())
}

fn statuses(_user: &User) -> Pin<Box<dyn Future<Output = laravel::Result<Vec<SelectOption>>> + Send + '_>> {
    Box::pin(async { Ok(vec![]) })
}

struct FilterableText;

struct DuplicateFilters;

macro_rules! vehicles_resource {
    ($name:ident, $key:literal, $fields:expr, $filters:expr) => {
        impl Resource for $name {
            type Model = Vehicle;
            type User = User;

            const KEY: &'static str = $key;
            const LABEL: &'static str = "Vehicles";
            const NAME: &'static str = "Vehicle";

            fn fields() -> Vec<Field<Vehicle, User>> {
                $fields
            }

            fn filters() -> Vec<Filter<Vehicle, User>> {
                $filters
            }

            fn query() -> Builder<Vehicle> {
                Vehicle::query()
            }

            fn record_id(vehicle: &Vehicle) -> u64 {
                vehicle.id
            }

            async fn view_any(_user: &User) -> laravel::Result<Access> {
                Ok(Access::allow())
            }

            async fn create(_user: &User) -> laravel::Result<Access> {
                Ok(Access::allow())
            }

            async fn view(_user: &User, _vehicle: &Vehicle) -> laravel::Result<Access> {
                Ok(Access::allow())
            }

            async fn update(_user: &User, _vehicle: &Vehicle) -> laravel::Result<Access> {
                Ok(Access::allow())
            }

            async fn delete(_user: &User, _vehicle: &Vehicle) -> laravel::Result<Access> {
                Ok(Access::allow())
            }
        }
    };
}

vehicles_resource!(
    FilterableText,
    "plain-vehicles",
    vec![Field::text("Make", Vehicle::make).filterable()],
    vec![]
);

vehicles_resource!(
    DuplicateFilters,
    "twice-vehicles",
    vec![
        Field::badge("Status", Vehicle::status)
            .map([("out", "info")])
            .filterable()
    ],
    vec![Filter::select("status", "Status", statuses, |_user, query, _value| {
        query
    })]
);

#[test]
fn filterable_text_fails_boot() {
    let error = panel::Erased::<FilterableText>::default().validate().unwrap_err();

    assert_eq!(error, r#"panel: field "make" on "plain-vehicles" can't be filtered"#);
}

#[test]
fn duplicate_filter_keys_fail_boot() {
    let error = panel::Erased::<DuplicateFilters>::default().validate().unwrap_err();

    assert_eq!(error, r#"panel: two filters on "twice-vehicles" use the key "status""#);
}
