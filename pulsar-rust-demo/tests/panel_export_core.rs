use laravel::auth::Access;
use laravel::db::{Builder, Values};
use laravel::testing::prelude::*;
use panel::{Field, Resource};
use serde_json::Value;

use app::admin::VehiclesResource;
use app::models::{User, Vehicle};
use app::seeders;

const HEADERS: [&str; 14] = [
    "id",
    "year",
    "make",
    "model",
    "vin",
    "license_plate",
    "location_id",
    "color",
    "mileage",
    "fuel_type",
    "seats",
    "status",
    "notes",
    "updated_at",
];

struct HiddenFirstVehicle;

impl Resource for HiddenFirstVehicle {
    type Model = Vehicle;
    type User = User;

    const KEY: &'static str = "vehicles";
    const LABEL: &'static str = "Vehicles";
    const NAME: &'static str = "Vehicle";

    fn fields() -> Vec<Field<Vehicle, User>> {
        VehiclesResource::fields()
    }

    fn filters() -> Vec<panel::Filter<Vehicle, User>> {
        VehiclesResource::filters()
    }

    fn actions() -> Vec<panel::Action<Vehicle, User>> {
        VehiclesResource::actions()
    }

    fn lenses() -> Vec<panel::Lens<Vehicle, User>> {
        VehiclesResource::lenses()
    }

    fn query() -> Builder<Vehicle> {
        VehiclesResource::query()
    }

    fn record_id(vehicle: &Vehicle) -> u64 {
        vehicle.id
    }

    fn title(vehicle: &Vehicle) -> String {
        VehiclesResource::title(vehicle)
    }

    async fn scope(user: &User, query: Builder<Vehicle>) -> laravel::Result<Builder<Vehicle>> {
        VehiclesResource::scope(user, query).await
    }

    async fn view_any(user: &User) -> laravel::Result<Access> {
        VehiclesResource::view_any(user).await
    }

    async fn create(user: &User) -> laravel::Result<Access> {
        VehiclesResource::create(user).await
    }

    async fn update(user: &User, vehicle: &Vehicle) -> laravel::Result<Access> {
        VehiclesResource::update(user, vehicle).await
    }

    async fn delete(user: &User, vehicle: &Vehicle) -> laravel::Result<Access> {
        VehiclesResource::delete(user, vehicle).await
    }

    async fn view(user: &User, vehicle: &Vehicle) -> laravel::Result<Access> {
        if vehicle.id == 1 {
            return Ok(Access::deny("hidden"));
        }

        VehiclesResource::view(user, vehicle).await
    }
}

fn sheets_panel() -> panel::PanelServiceProvider<User> {
    app::panel().spreadsheets(app::testing::json_spreadsheets())
}

fn app_with_sheets() -> Application {
    app::testing::configure_with(sheets_panel()).create()
}

fn app_without_sheets() -> Application {
    app::testing::configure_with(app::panel_with::<app::admin::FleetPermissions>()).create()
}

fn app_hiding_the_first_vehicle() -> Application {
    let panel = panel::PanelServiceProvider::new()
        .name("Fleet Rust")
        .replacing_inertia::<app::http::middleware::HandleInertiaRequests>()
        .resource::<HiddenFirstVehicle>()
        .resource::<app::admin::CompaniesResource>()
        .resource::<app::admin::DriversResource>()
        .resource::<app::admin::LocationsResource>()
        .resource::<app::admin::ReservationsResource>()
        .resource::<app::admin::UnavailabilitiesResource>()
        .resource::<app::admin::UsersResource>()
        .activity::<app::admin::FleetActivity>()
        .tool::<app::admin::FindAvailableVehicles>()
        .permissions::<app::admin::FleetPermissions>()
        .teams(app::admin::teams)
        .gate(|_user: &User| panel::team_id().is_some())
        .spreadsheets(app::testing::json_spreadsheets());

    app::testing::configure_with(panel).create()
}

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

async fn exported(app: &Application, user: &User, path: &str) -> Value {
    let response = app.get(path).acting_as(user).await;
    assert_eq!(response.status(), 200, "{path}: {}", response.text());

    serde_json::from_str(&response.text()).expect("the fake writes JSON")
}

async fn page_at(app: &Application, user: &User, path: &str) -> Value {
    let response = app
        .get(path)
        .acting_as(user)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;
    assert_eq!(response.status(), 200, "{path} is not OK: {}", response.text());
    serde_json::from_str(&response.text()).expect("a page object")
}

async fn index_total(app: &Application, user: &User, path: &str) -> u64 {
    page_at(app, user, path).await["props"]["pagination"]["total"]
        .as_u64()
        .expect("a total")
}

fn column(sheet: &Value, row: &Value, header: &str) -> Value {
    let index = sheet["headers"]
        .as_array()
        .expect("headers")
        .iter()
        .position(|each| each == header)
        .unwrap_or_else(|| panic!("no {header} column"));

    row[index].clone()
}

fn ids(sheet: &Value) -> Vec<u64> {
    rows(sheet)
        .iter()
        .map(|row| column(sheet, row, "id").as_u64().expect("an integer id"))
        .collect()
}

fn rows(sheet: &Value) -> Vec<Value> {
    sheet["rows"].as_array().cloned().expect("rows")
}

fn row_of(sheet: &Value, id: u64) -> Value {
    let position = ids(sheet)
        .iter()
        .position(|each| *each == id)
        .expect("the vehicle is exported");

    rows(sheet)[position].clone()
}

#[laravel::test(app = app_with_sheets)]
async fn export_writes_the_detail_columns_of_every_record(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let response = app.get("/admin/resources/vehicles/export/csv").acting_as(&admin).await;

    assert_eq!(response.status(), 200);
    assert_eq!(
        response.header("content-disposition").unwrap_or_default(),
        "attachment; filename=\"vehicles.csv\""
    );
    assert!(
        response
            .header("content-type")
            .unwrap_or_default()
            .starts_with("text/csv")
    );
    let sheet: Value = serde_json::from_str(&response.text()).expect("JSON");
    assert_eq!(sheet["format"], "csv");
    assert_eq!(sheet["headers"], serde_json::json!(HEADERS));
    let total = Vehicle::query().count().await?;
    assert_eq!(rows(&sheet).len() as u64, total);
    assert!(total >= 10);
    let listed = ids(&sheet);
    assert!(
        listed.windows(2).all(|pair| pair[0] > pair[1]),
        "ids {listed:?} are not newest first"
    );
    let vehicle = Vehicle::query().filter(Vehicle::id.eq(1_u64)).first_or_fail().await?;
    let row = row_of(&sheet, 1);
    assert_eq!(column(&sheet, &row, "year"), serde_json::json!(vehicle.year));
    assert_eq!(column(&sheet, &row, "make"), serde_json::json!(vehicle.make));
    assert_eq!(column(&sheet, &row, "vin"), serde_json::json!(vehicle.vin));
    assert_eq!(
        column(&sheet, &row, "location_id"),
        serde_json::json!(vehicle.location_id)
    );
    assert_eq!(column(&sheet, &row, "mileage"), serde_json::json!(vehicle.mileage));
    assert_eq!(column(&sheet, &row, "fuel_type"), serde_json::json!(vehicle.fuel_type));
    assert_eq!(column(&sheet, &row, "status"), serde_json::json!(vehicle.status));
    let detail = page_at(&app, &admin, "/admin/resources/vehicles/1").await;
    assert_eq!(
        column(&sheet, &row, "updated_at"),
        detail["props"]["record"]["values"]["updated_at"]
    );
    Ok(())
}

#[laravel::test(app = app_with_sheets)]
async fn export_keeps_to_the_search_and_filters(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let query = "?search=o&filter_fuel_type=ev";

    let sheet = exported(&app, &admin, &format!("/admin/resources/vehicles/export/xlsx{query}")).await;

    assert_eq!(sheet["format"], "xlsx");
    let want = index_total(&app, &admin, &format!("/admin/resources/vehicles{query}")).await;
    assert!(want > 0);
    assert_eq!(rows(&sheet).len() as u64, want);
    for row in rows(&sheet) {
        assert_eq!(column(&sheet, &row, "fuel_type"), "ev");
    }
    Ok(())
}

#[laravel::test(app = app_with_sheets)]
async fn export_keeps_to_the_scope(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let coordinator = user("coordinator@acme.test").await?;

    let sheet = exported(&app, &coordinator, "/admin/resources/vehicles/export/csv").await;

    let want = index_total(&app, &coordinator, "/admin/resources/vehicles").await;
    let everyone = index_total(&app, &admin, "/admin/resources/vehicles").await;
    assert_eq!(rows(&sheet).len() as u64, want);
    assert!(want < everyone);
    Ok(())
}

#[laravel::test(app = app_hiding_the_first_vehicle)]
async fn export_leaves_out_records_the_view_policy_refuses(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let sheet = exported(&app, &admin, "/admin/resources/vehicles/export/csv").await;

    let listed = ids(&sheet);
    assert!(!listed.contains(&1) && listed.contains(&2), "ids = {listed:?}");
    Ok(())
}

#[laravel::test(app = app_with_sheets)]
async fn csv_export_defuses_formulas(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let notes = [
        (1_u64, "=1+1", "'=1+1"),
        (2, "+cmd", "'+cmd"),
        (3, "-2", "'-2"),
        (4, "@sum", "'@sum"),
        (5, "'quoted", "''quoted"),
        (6, "plain", "plain"),
    ];
    for (id, note, _) in notes {
        Vehicle::query()
            .filter(Vehicle::id.eq(id))
            .update_values(Values::new().set("notes", note))
            .await?;
    }

    let csv = exported(&app, &admin, "/admin/resources/vehicles/export/csv").await;
    let xlsx = exported(&app, &admin, "/admin/resources/vehicles/export/xlsx").await;

    for (id, note, escaped) in notes {
        assert_eq!(
            column(&csv, &row_of(&csv, id), "notes"),
            escaped,
            "csv notes of vehicle {id}"
        );
        assert_eq!(
            column(&xlsx, &row_of(&xlsx, id), "notes"),
            note,
            "xlsx notes of vehicle {id}"
        );
    }
    Ok(())
}

#[laravel::test(app = app_with_sheets)]
async fn export_needs_a_known_format_and_resource(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.get("/admin/resources/vehicles/export/ods")
        .acting_as(&admin)
        .await
        .assert_status(404);
    app.get("/admin/resources/nothing/export/csv")
        .acting_as(&admin)
        .await
        .assert_status(404);
    Ok(())
}

#[laravel::test(app = app_without_sheets)]
async fn export_needs_the_integration(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.get("/admin/resources/vehicles/export/csv")
        .acting_as(&admin)
        .await
        .assert_status(404);
    let page = page_at(&app, &admin, "/admin/resources/vehicles").await;
    assert_eq!(page["props"]["export_url"], Value::Null);
    assert_eq!(page["props"]["import_url"], Value::Null);
    Ok(())
}

#[laravel::test(app = app_with_sheets)]
async fn index_props_offer_export_with_the_integration(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let index = page_at(&app, &admin, "/admin/resources/vehicles").await;
    let lens = page_at(&app, &admin, "/admin/resources/vehicles/lenses/high-mileage").await;

    assert_eq!(index["props"]["export_url"], "/admin/resources/vehicles/export");
    assert_eq!(lens["props"]["export_url"], Value::Null);
    assert_eq!(lens["props"]["import_url"], Value::Null);
    Ok(())
}
