use laravel::auth::Access;
use laravel::db::Builder;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use panel::{ErasedResource, Field, Lens, Resource};
use serde_json::{Value, json};

use app::models::{Driver, User, Vehicle};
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

fn attributes(props: &Value) -> Vec<String> {
    props["fields"]
        .as_array()
        .expect("fields is a list")
        .iter()
        .filter_map(|field| field["attribute"].as_str().map(str::to_owned))
        .collect()
}

fn validate_against(schema: &str, props: &Value) {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
    let mut child = std::process::Command::new("node")
        .arg(format!("{root}/scripts/validate-protocol.cjs"))
        .arg(root)
        .arg(schema)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("node runs");
    std::io::Write::write_all(child.stdin.as_mut().expect("stdin"), props.to_string().as_bytes())
        .expect("props are written");
    let output = child.wait_with_output().expect("the validator finishes");
    let result: Value = serde_json::from_slice(&output.stdout).expect("the validator prints JSON");
    assert_eq!(result["ok"], true, "props do not match {schema}: {}", result["errors"]);
}

#[laravel::test]
async fn vehicles_high_mileage_lens(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let page = page_at(&app, &admin, "/admin/resources/vehicles/lenses/high-mileage").await;

    assert_eq!(page["component"], "Panel/Lens");
    let props = &page["props"];
    assert_eq!(row_ids(props), [10, 2]);
    assert_eq!(
        attributes(props),
        ["year", "make", "model", "license_plate", "location_id", "mileage"]
    );
    assert_eq!(props["lens"], json!({ "key": "high-mileage", "label": "High mileage" }));
    validate_against("lens", props);
    Ok(())
}

#[laravel::test]
async fn drivers_licenses_expiring_lens(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let expiry = laravel::time::today().checked_add(30.days()).expect("a date");
    let soon = create!(Driver::factory() { license_expiry: expiry }).await?;

    let page = page_at(&app, &admin, "/admin/resources/drivers/lenses/licenses-expiring").await;

    let ids = row_ids(&page["props"]);
    assert!(ids.contains(&soon.id) && !ids.contains(&1), "rows = {ids:?}");
    assert!(attributes(&page["props"]).contains(&"license_expiry".to_owned()));
    Ok(())
}

#[laravel::test]
async fn lens_stays_in_scope(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = user("coordinator@acme.test").await?;

    let page = page_at(&app, &coordinator, "/admin/resources/vehicles/lenses/high-mileage").await;

    assert_eq!(row_ids(&page["props"]), [2]);
    Ok(())
}

#[laravel::test]
async fn unknown_lens_is_not_found(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let response = app.get("/admin/resources/vehicles/lenses/nope").acting_as(&admin).await;

    assert_eq!(response.status(), 404);
    Ok(())
}

#[laravel::test]
async fn edit_form_still_opens(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    assert_eq!(
        app.get("/admin/resources/vehicles/1/edit")
            .acting_as(&admin)
            .await
            .status(),
        200
    );
    assert_eq!(
        app.get("/admin/resources/vehicles/1/history")
            .acting_as(&admin)
            .await
            .status(),
        404
    );
    Ok(())
}

#[laravel::test]
async fn lens_applies_filters_and_search(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let page = page_at(
        &app,
        &admin,
        "/admin/resources/vehicles/lenses/high-mileage?search=Cadillac&filter_location_id=1",
    )
    .await;

    let props = &page["props"];
    assert_eq!(row_ids(props), [2]);
    assert_eq!(props["search"], "Cadillac");
    let location = props["filters"]
        .as_array()
        .expect("filters is a list")
        .iter()
        .find(|filter| filter["key"] == "location_id")
        .expect("a location filter");
    assert_eq!(location["value"], 1);
    Ok(())
}

#[laravel::test]
async fn index_lists_lenses(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let page = page_at(&app, &admin, "/admin/resources/vehicles").await;

    assert_eq!(
        page["props"]["lenses"],
        json!([{ "key": "high-mileage", "label": "High mileage", "href": "/admin/resources/vehicles/lenses/high-mileage" }])
    );
    Ok(())
}

struct TwoLenses;

struct BadLensKey;

macro_rules! vehicles_with_lenses {
    ($name:ident, $key:literal, $lenses:expr) => {
        impl Resource for $name {
            type Model = Vehicle;
            type User = User;

            const KEY: &'static str = $key;
            const LABEL: &'static str = "Vehicles";
            const NAME: &'static str = "Vehicle";

            fn fields() -> Vec<Field<Vehicle, User>> {
                vec![Field::text("Make", Vehicle::make)]
            }

            fn lenses() -> Vec<Lens<Vehicle, User>> {
                $lenses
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

vehicles_with_lenses!(
    TwoLenses,
    "twice-vehicles",
    vec![
        Lens::new("open", "Open", |_user, query| query),
        Lens::new("open", "Also open", |_user, query| query),
    ]
);

vehicles_with_lenses!(
    BadLensKey,
    "odd-vehicles",
    vec![Lens::new("Open Ones", "Open", |_user, query| query)]
);

#[test]
fn duplicate_lens_keys_fail_boot() {
    let error = panel::Erased::<TwoLenses>::default().validate().unwrap_err();

    assert_eq!(error, r#"panel: two lenses on "twice-vehicles" use the key "open""#);
}

#[test]
fn lens_key_must_be_url_safe() {
    let error = panel::Erased::<BadLensKey>::default().validate().unwrap_err();

    assert!(error.contains(r#"lens key "Open Ones""#), "{error}");
}

#[laravel::test]
async fn high_mileage_lens_orders_by_mileage(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let newest = create!(Vehicle::factory() { mileage: 20_500 }).await?;

    let page = page_at(&app, &admin, "/admin/resources/vehicles/lenses/high-mileage").await;

    assert_eq!(row_ids(&page["props"]), [10, 2, newest.id]);
    Ok(())
}
