use std::marker::PhantomData;

use laravel::auth::Access;
use laravel::db::Builder;
use laravel::model::{create, model};
use laravel::testing::prelude::*;
use laravel::time::{SignedDuration, Timestamp};
use panel::{ErasedResource, Field, Lens, Order, Resource};
use serde_json::{Value, json};

use app::admin::{LocationsResource, UnavailabilitiesResource, VehiclesResource};
use app::models::{Location, Unavailability, User, Vehicle};
use app::seeders;

const VEHICLE_IDS_BY_MILEAGE: [u64; 12] = [7, 3, 11, 8, 1, 6, 9, 4, 12, 5, 2, 10];

const NEWEST_FIRST: [u64; 12] = [12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1];

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

async fn page_at(app: &Application, path: &str) -> laravel::Result<Value> {
    page_as(app, "admin@fleet.test", path).await
}

async fn page_as(app: &Application, email: &str, path: &str) -> laravel::Result<Value> {
    let visitor = user(email).await?;
    let response = app
        .get(path)
        .acting_as(&visitor)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;
    assert_eq!(response.status(), 200, "{path} is not OK: {}", response.text());
    let page: Value = serde_json::from_str(&response.text()).expect("a page object");

    Ok(page["props"].clone())
}

async fn sorted_vehicles(app: &Application, query: &str) -> laravel::Result<Value> {
    page_at(app, &format!("/admin/resources/vehicles{query}")).await
}

async fn relation_of(app: &Application, path: &str, name: &str) -> laravel::Result<Value> {
    let admin = user("admin@fleet.test").await?;
    let response = app
        .get(path)
        .acting_as(&admin)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .header("x-inertia-partial-data", format!("relations.{name}"))
        .header("x-inertia-partial-component", "Panel/ResourceDetail")
        .await;
    assert_eq!(response.status(), 200, "{path} is not OK");
    let page: Value = serde_json::from_str(&response.text()).expect("a page object");

    Ok(page["props"]["relations"][name].clone())
}

fn rows_of(props: &Value) -> Vec<Value> {
    props["rows"].as_array().cloned().expect("rows is a list")
}

fn row_ids(props: &Value) -> Vec<u64> {
    rows_of(props).iter().filter_map(|row| row["id"].as_u64()).collect()
}

fn reversed(ids: &[u64]) -> Vec<u64> {
    ids.iter().rev().copied().collect()
}

fn sortable_of(props: &Value, attribute: &str) -> Value {
    props["fields"]
        .as_array()
        .expect("fields is a list")
        .iter()
        .find(|field| field["attribute"] == attribute)
        .map(|field| field["sortable"].clone())
        .unwrap_or_else(|| panic!("no {attribute:?} field"))
}

fn sort_prop(
    field: &str,
    direction: &str,
    label: &str,
    is_default: bool,
    default_field: &str,
    default_direction: &str,
) -> Value {
    json!({
        "field": field,
        "direction": direction,
        "label": label,
        "default": is_default,
        "default_field": default_field,
        "default_direction": default_direction,
    })
}

fn newest_first_sort() -> Value {
    sort_prop("id", "desc", "Newest first", true, "id", "desc")
}

/// A relation card's props, which the field schema defines.
const RELATION_INDEX_SCHEMA: &str = "field#/$defs/relationIndex";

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
async fn index_sorts_by_a_column_both_ways(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let ascending = sorted_vehicles(&app, "?sort=mileage&direction=asc").await?;
    assert_eq!(row_ids(&ascending), VEHICLE_IDS_BY_MILEAGE);
    assert_eq!(
        ascending["sort"],
        sort_prop("mileage", "asc", "Mileage", false, "id", "desc")
    );
    validate_against("resource-index", &ascending);

    let descending = sorted_vehicles(&app, "?sort=mileage&direction=desc").await?;
    assert_eq!(row_ids(&descending), reversed(&VEHICLE_IDS_BY_MILEAGE));
    assert_eq!(
        descending["sort"],
        sort_prop("mileage", "desc", "Mileage", false, "id", "desc")
    );
    Ok(())
}

#[laravel::test]
async fn index_without_a_sort_is_newest_first_and_says_so(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let props = sorted_vehicles(&app, "").await?;

    assert!(
        props.as_object().expect("props").contains_key("sort"),
        "sort is missing"
    );
    assert_eq!(props["sort"], newest_first_sort());
    validate_against("resource-index", &props);
    assert_eq!(row_ids(&props), NEWEST_FIRST);
    for attribute in ["make", "mileage", "location_id", "status"] {
        assert_eq!(sortable_of(&props, attribute), true, "{attribute} sortable");
    }
    Ok(())
}

#[laravel::test]
async fn relation_kinds_sort_only_by_their_own_column(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let detail = page_at(&app, "/admin/resources/vehicles/1").await?;

    for (attribute, want) in [
        ("location_id", true),
        ("reservations", false),
        ("unavailabilities", false),
        ("features", false),
        ("photos", false),
    ] {
        assert_eq!(sortable_of(&detail, attribute), want, "{attribute} sortable");
    }
    let unavailability = page_at(&app, "/admin/resources/unavailabilities/1").await?;
    assert_eq!(sortable_of(&unavailability, "unavailable"), false, "morph_to sortable");
    Ok(())
}

#[laravel::test]
async fn belongs_to_sorts_by_its_foreign_key(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let props = sorted_vehicles(&app, "?sort=location_id&direction=asc").await?;

    assert_eq!(
        row_ids(&props),
        [2, 1, 3, 5, 4, 7, 6, 8, 9, 10, 12, 11],
        "by location then newest first"
    );
    Ok(())
}

#[laravel::test]
async fn sorts_that_are_not_allowed_are_ignored(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    for (name, query) in [
        ("undeclared column", "sort=password&direction=asc"),
        ("the id column", "sort=id&direction=asc"),
        ("hidden from the index", "sort=vin&direction=asc"),
        ("no column", "sort=reservations&direction=asc"),
        ("missing direction", "sort=mileage"),
        ("unknown direction", "sort=mileage&direction=up"),
        (
            "injection through the field",
            "sort=id%3Bdrop+table+vehicles&direction=asc",
        ),
        ("injection through the direction", "sort=mileage&direction=asc%3B--"),
    ] {
        let props = sorted_vehicles(&app, &format!("?{query}")).await?;

        assert_eq!(props["sort"], newest_first_sort(), "{name}");
        assert_eq!(row_ids(&props), NEWEST_FIRST, "{name}: want the default order");
    }
    assert_eq!(Vehicle::query().count().await?, 12, "the table should be untouched");
    Ok(())
}

/// A change to the demo's vehicles resource, for one test's panel.
trait VehiclesVariant: Send + Sync + 'static {
    fn fields() -> Vec<Field<Vehicle, User>> {
        VehiclesResource::fields()
    }

    fn narrow(query: Builder<Vehicle>) -> Builder<Vehicle> {
        query
    }

    fn order_by() -> Vec<Order<Vehicle>> {
        VehiclesResource::order_by()
    }

    fn lenses() -> Vec<Lens<Vehicle, User>> {
        VehiclesResource::lenses()
    }
}

/// The demo's vehicles resource with a variant's fields, default order and
/// lenses, and its scope narrowed by the variant. Every other trait item
/// forwards to the demo's resource.
struct Vehicles<V>(PhantomData<fn() -> V>);

impl<V: VehiclesVariant> Resource for Vehicles<V> {
    type Model = Vehicle;
    type User = User;

    const KEY: &'static str = VehiclesResource::KEY;
    const LABEL: &'static str = VehiclesResource::LABEL;
    const NAME: &'static str = VehiclesResource::NAME;
    const GLOBALLY_SEARCHABLE: bool = VehiclesResource::GLOBALLY_SEARCHABLE;
    const GROUP: Option<&'static str> = VehiclesResource::GROUP;
    const ICON: Option<&'static str> = VehiclesResource::ICON;
    const ADMIN: bool = VehiclesResource::ADMIN;
    const LIVE: bool = VehiclesResource::LIVE;

    fn fields() -> Vec<Field<Vehicle, User>> {
        V::fields()
    }

    fn query() -> Builder<Vehicle> {
        VehiclesResource::query()
    }

    fn actions() -> Vec<panel::Action<Vehicle, User>> {
        VehiclesResource::actions()
    }

    fn filters() -> Vec<panel::Filter<Vehicle, User>> {
        VehiclesResource::filters()
    }

    fn lenses() -> Vec<Lens<Vehicle, User>> {
        V::lenses()
    }

    fn order_by() -> Vec<Order<Vehicle>> {
        V::order_by()
    }

    fn record_id(vehicle: &Vehicle) -> u64 {
        vehicle.id
    }

    fn title(vehicle: &Vehicle) -> String {
        VehiclesResource::title(vehicle)
    }

    async fn scope(user: &User, query: Builder<Vehicle>) -> laravel::Result<Builder<Vehicle>> {
        Ok(V::narrow(VehiclesResource::scope(user, query).await?))
    }

    async fn defaults(user: &User, values: laravel::db::Values) -> laravel::Result<laravel::db::Values> {
        VehiclesResource::defaults(user, values).await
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
        VehiclesResource::view(user, vehicle).await
    }
}

/// The demo's locations resource. A has-many card reads through the resource
/// type it names, so its vehicles card points at the variant.
struct Locations<V>(PhantomData<fn() -> V>);

impl<V: VehiclesVariant> Resource for Locations<V> {
    type Model = Location;
    type User = User;

    const KEY: &'static str = LocationsResource::KEY;
    const LABEL: &'static str = LocationsResource::LABEL;
    const NAME: &'static str = LocationsResource::NAME;
    const GLOBALLY_SEARCHABLE: bool = LocationsResource::GLOBALLY_SEARCHABLE;
    const GROUP: Option<&'static str> = LocationsResource::GROUP;
    const ICON: Option<&'static str> = LocationsResource::ICON;
    const ADMIN: bool = LocationsResource::ADMIN;
    const LIVE: bool = LocationsResource::LIVE;

    fn fields() -> Vec<Field<Location, User>> {
        LocationsResource::fields()
            .into_iter()
            .map(|field| match field.attribute {
                "vehicles" => Field::has_many::<Vehicles<V>>("Vehicles", Vehicle::location_id),
                _ => field,
            })
            .collect()
    }

    fn filters() -> Vec<panel::Filter<Location, User>> {
        LocationsResource::filters()
    }

    fn lenses() -> Vec<Lens<Location, User>> {
        LocationsResource::lenses()
    }

    fn actions() -> Vec<panel::Action<Location, User>> {
        LocationsResource::actions()
    }

    fn order_by() -> Vec<Order<Location>> {
        LocationsResource::order_by()
    }

    fn query() -> Builder<Location> {
        LocationsResource::query()
    }

    fn record_id(location: &Location) -> u64 {
        location.id
    }

    fn title(location: &Location) -> String {
        LocationsResource::title(location)
    }

    async fn scope(user: &User, query: Builder<Location>) -> laravel::Result<Builder<Location>> {
        LocationsResource::scope(user, query).await
    }

    async fn defaults(user: &User, values: laravel::db::Values) -> laravel::Result<laravel::db::Values> {
        LocationsResource::defaults(user, values).await
    }

    async fn view_any(user: &User) -> laravel::Result<Access> {
        LocationsResource::view_any(user).await
    }

    async fn create(user: &User) -> laravel::Result<Access> {
        LocationsResource::create(user).await
    }

    async fn update(user: &User, location: &Location) -> laravel::Result<Access> {
        LocationsResource::update(user, location).await
    }

    async fn delete(user: &User, location: &Location) -> laravel::Result<Access> {
        LocationsResource::delete(user, location).await
    }

    async fn view(user: &User, location: &Location) -> laravel::Result<Access> {
        LocationsResource::view(user, location).await
    }
}

fn app_with_vehicles<V: VehiclesVariant>() -> Application {
    let provider = app::panel()
        .replacing_resource::<Vehicles<V>>()
        .replacing_resource::<Locations<V>>()
        .mcp()
        .spreadsheets(app::testing::json_spreadsheets());

    app::testing::configure_with(provider).create()
}

struct MileageUnsortable;

impl VehiclesVariant for MileageUnsortable {
    fn fields() -> Vec<Field<Vehicle, User>> {
        VehiclesResource::fields()
            .into_iter()
            .map(|field| match field.attribute {
                "mileage" => field.sortable(false),
                _ => field,
            })
            .collect()
    }
}

fn app_with_mileage_unsortable() -> Application {
    app_with_vehicles::<MileageUnsortable>()
}

#[laravel::test(app = app_with_mileage_unsortable)]
async fn a_field_turned_unsortable_is_ignored(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let props = sorted_vehicles(&app, "?sort=mileage&direction=asc").await?;

    assert_eq!(props["sort"], newest_first_sort());
    assert_eq!(row_ids(&props), NEWEST_FIRST, "want the default order");
    assert_eq!(sortable_of(&props, "mileage"), false);
    Ok(())
}

#[laravel::test]
async fn sorting_by_a_repeated_value_never_repeats_a_row_across_pages(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    for index in 0..30 {
        create!(Vehicle {
            location_id: 1,
            year: 2024,
            make: "Volvo",
            model: "XC90",
            vin: format!("SORT{index:013}"),
            license_plate: format!("SORT-{index:04}"),
            fuel_type: "gas",
            color: "#1e3a8a",
            mileage: 1,
            seats: 5,
            status: "available",
        })
        .await?;
    }

    let first = rows_of(&sorted_vehicles(&app, "?sort=status&direction=asc").await?);
    let second = rows_of(&sorted_vehicles(&app, "?sort=status&direction=asc&page=2").await?);

    let rows: Vec<Value> = first.iter().chain(&second).cloned().collect();
    assert_eq!(rows.len(), 42, "rows across both pages");
    let mut seen = std::collections::HashSet::new();
    let mut previous = String::new();
    for row in &rows {
        assert!(
            seen.insert(row["id"].as_u64()),
            "vehicle {} is on both pages",
            row["id"]
        );
        let status = row["values"]["status"].as_str().expect("a status").to_owned();
        assert!(status >= previous, "status {status:?} follows {previous:?}");
        previous = status;
    }
    assert!(
        first[0]["id"].as_u64() > first[1]["id"].as_u64(),
        "equal statuses should be newest first, got {} then {}",
        first[0]["id"],
        first[1]["id"]
    );
    Ok(())
}

#[laravel::test]
async fn sorting_keeps_the_search_and_filters(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let ids = row_ids(&sorted_vehicles(&app, "?search=a&filter_status=available&sort=mileage&direction=desc").await?);
    let unsorted = row_ids(&sorted_vehicles(&app, "?search=a&filter_status=available").await?);

    assert!(
        !ids.is_empty() && ids.len() == unsorted.len(),
        "sorted rows = {ids:?}, unsorted = {unsorted:?}; sorting should not change which rows show"
    );
    let want: Vec<u64> = reversed(&VEHICLE_IDS_BY_MILEAGE)
        .into_iter()
        .filter(|id| unsorted.contains(id))
        .collect();
    assert_eq!(ids, want);
    Ok(())
}

#[laravel::test]
async fn lens_sort_replaces_the_lens_order(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let lens = "/admin/resources/vehicles/lenses/high-mileage";

    let own = page_at(&app, lens).await?;
    assert_eq!(row_ids(&own), [10, 2], "want the lens's mileage order");
    assert_eq!(
        own["sort"],
        sort_prop("mileage", "desc", "Mileage", true, "mileage", "desc")
    );
    validate_against("lens", &own);

    let sorted = page_at(&app, &format!("{lens}?sort=mileage&direction=asc")).await?;
    assert_eq!(row_ids(&sorted), [2, 10], "want lowest mileage first");
    assert_eq!(
        sorted["sort"],
        sort_prop("mileage", "asc", "Mileage", false, "mileage", "desc")
    );
    validate_against("lens", &sorted);

    let off_lens = page_at(&app, &format!("{lens}?sort=status&direction=asc")).await?;
    assert_eq!(
        row_ids(&off_lens),
        [10, 2],
        "a field the lens doesn't show can't sort it"
    );
    assert_eq!(
        off_lens["sort"],
        sort_prop("mileage", "desc", "Mileage", true, "mileage", "desc")
    );
    Ok(())
}

#[laravel::test]
async fn relation_card_sorts_with_its_own_params(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let location = "/admin/resources/locations/1";

    let plain = relation_of(&app, location, "vehicles").await?;
    assert_eq!(row_ids(&plain), [2, 1], "want newest first");
    assert_eq!(plain["sort"], newest_first_sort());

    let sorted = relation_of(
        &app,
        &format!("{location}?vehicles_sort=mileage&vehicles_direction=asc"),
        "vehicles",
    )
    .await?;
    assert_eq!(row_ids(&sorted), [1, 2], "want lowest mileage first");
    assert_eq!(
        sorted["sort"],
        sort_prop("mileage", "asc", "Mileage", false, "id", "desc")
    );

    for query in [
        "?sort=mileage&direction=asc",
        "?vehicles_sort=location_id&vehicles_direction=asc",
        "?vehicles_sort=password&vehicles_direction=asc",
    ] {
        let ignored = relation_of(&app, &format!("{location}{query}"), "vehicles").await?;
        assert_eq!(row_ids(&ignored), [2, 1], "{query}: want the default order");
        assert_eq!(ignored["sort"], newest_first_sort(), "{query}");
    }
    Ok(())
}

fn app_with_sheets() -> Application {
    app::testing::configure_with(app::panel().spreadsheets(app::testing::json_spreadsheets())).create()
}

async fn exported_ids(app: &Application, path: &str) -> laravel::Result<Vec<u64>> {
    exported_ids_as(app, "admin@fleet.test", path).await
}

async fn exported_ids_as(app: &Application, email: &str, path: &str) -> laravel::Result<Vec<u64>> {
    let visitor = user(email).await?;
    let response = app.get(path).acting_as(&visitor).await;
    assert_eq!(response.status(), 200, "{path}: {}", response.text());
    let sheet: Value = serde_json::from_str(&response.text()).expect("the fake writes JSON");
    let id = sheet["headers"]
        .as_array()
        .expect("headers")
        .iter()
        .position(|header| header == "id")
        .expect("an id column");

    Ok(sheet["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .map(|row| row[id].as_u64().expect("an integer id"))
        .collect())
}

#[laravel::test(app = app_with_sheets)]
async fn export_follows_the_sort(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let sorted = exported_ids(&app, "/admin/resources/vehicles/export/csv?sort=mileage&direction=asc").await?;
    assert_eq!(sorted, VEHICLE_IDS_BY_MILEAGE);

    let hidden = exported_ids(&app, "/admin/resources/vehicles/export/csv?sort=vin&direction=asc").await?;
    assert_eq!(
        hidden, NEWEST_FIRST,
        "want the default order for a field the index doesn't show"
    );
    Ok(())
}

#[laravel::test]
async fn translatable_fields_do_not_sort(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let detail = page_at(&app, "/admin/resources/locations/1").await?;
    assert_eq!(sortable_of(&detail, "pickup_instructions"), false);

    let plain = page_at(&app, "/admin/resources/locations").await?;
    let sorted = page_at(
        &app,
        "/admin/resources/locations?sort=pickup_instructions&direction=asc",
    )
    .await?;
    assert_eq!(sorted["sort"], newest_first_sort());
    assert_eq!(row_ids(&sorted), row_ids(&plain), "want the default order");
    Ok(())
}

#[laravel::test]
async fn user_title_does_not_sort(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let plain = page_at(&app, "/admin/resources/users").await?;
    assert_eq!(sortable_of(&plain, "title"), false);
    assert_eq!(sortable_of(&plain, "name"), true);

    let sorted = page_at(&app, "/admin/resources/users?sort=title&direction=asc").await?;
    assert_eq!(sorted["sort"], newest_first_sort());
    assert_eq!(row_ids(&sorted), row_ids(&plain), "want the default order");
    Ok(())
}

#[laravel::test]
async fn every_other_column_on_the_vehicles_index_sorts(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let props = sorted_vehicles(&app, "").await?;

    let fields = props["fields"].as_array().expect("fields is a list");
    for field in fields {
        assert_eq!(field["sortable"], true, "{} sortable", field["attribute"]);
    }
    let attributes: Vec<&str> = fields
        .iter()
        .map(|field| field["attribute"].as_str().expect("an attribute"))
        .collect();
    assert_eq!(
        attributes,
        [
            "year",
            "make",
            "model",
            "license_plate",
            "location_id",
            "mileage",
            "fuel_type",
            "status",
            "updated_at"
        ],
        "the index columns"
    );
    Ok(())
}

/// A scope that hides the Teslas and lists by licence plate. Plates run
/// FLT-0001 upward, so its order is oldest first: unlike both newest first and
/// any mileage order. A scope narrows rows and never orders them, so the
/// plate order never shows.
struct OrderedScope;

impl VehiclesVariant for OrderedScope {
    fn narrow(query: Builder<Vehicle>) -> Builder<Vehicle> {
        query
            .filter(Vehicle::make.ne("Tesla"))
            .order_by(Vehicle::license_plate.asc())
    }
}

fn app_with_an_ordered_scope() -> Application {
    app_with_vehicles::<OrderedScope>()
}

#[laravel::test(app = app_with_an_ordered_scope)]
async fn a_scope_never_orders(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let newest_first: Vec<u64> = vec![12, 11, 10, 8, 7, 6, 5, 4, 2, 1];
    let by_mileage_desc: Vec<u64> = vec![10, 2, 5, 12, 4, 6, 1, 8, 11, 7];
    let mut failures = Vec::new();
    let unsorted = sorted_vehicles(&app, "").await?;
    if unsorted["sort"] != newest_first_sort() {
        failures.push(format!(
            "unsorted index sort: got {}, want the default newest first, not the scope's plate order",
            unsorted["sort"]
        ));
    }
    let mut expect = |what: &str, got: Vec<u64>, want: &[u64]| {
        if got != want {
            failures.push(format!("{what}: got {got:?}, want {want:?}"));
        }
    };

    let plain = row_ids(&unsorted);
    expect("unsorted index, newest first", plain.clone(), &newest_first);
    let sorted = row_ids(&sorted_vehicles(&app, "?sort=mileage&direction=desc").await?);
    expect("sorted index, highest mileage first", sorted.clone(), &by_mileage_desc);
    let mut sorted_set = sorted.clone();
    sorted_set.sort_unstable();
    let mut plain_set = plain.clone();
    plain_set.sort_unstable();
    expect("the rows the sort shows", sorted_set, &plain_set);

    let lens = "/admin/resources/vehicles/lenses/high-mileage";
    expect(
        "unsorted lens, the lens's mileage order",
        row_ids(&page_at(&app, lens).await?),
        &[10, 2],
    );
    expect(
        "sorted lens, highest mileage first",
        row_ids(&page_at(&app, &format!("{lens}?sort=mileage&direction=desc")).await?),
        &[10, 2],
    );

    let location = "/admin/resources/locations/1";
    expect(
        "unsorted relation, newest first",
        row_ids(&relation_of(&app, location, "vehicles").await?),
        &[2, 1],
    );
    expect(
        "sorted relation, highest mileage first",
        row_ids(
            &relation_of(
                &app,
                &format!("{location}?vehicles_sort=mileage&vehicles_direction=desc"),
                "vehicles",
            )
            .await?,
        ),
        &[2, 1],
    );

    expect(
        "unsorted export, newest first",
        exported_ids(&app, "/admin/resources/vehicles/export/csv").await?,
        &newest_first,
    );
    expect(
        "sorted export, highest mileage first",
        exported_ids(&app, "/admin/resources/vehicles/export/csv?sort=mileage&direction=desc").await?,
        &by_mileage_desc,
    );

    expect("the list tool, newest first", listed_ids(&app).await?, &newest_first);
    let found = global_search_ids(&app, "flt").await?;
    expect("global search, newest first", found, &newest_first[..5]);

    assert!(failures.is_empty(), "{}", failures.join("\n"));
    Ok(())
}

/// A scope that joins vehicles to themselves, so every column name is on two
/// tables and only a qualified column reads.
struct SelfJoiningScope;

impl VehiclesVariant for SelfJoiningScope {
    fn narrow(query: Builder<Vehicle>) -> Builder<Vehicle> {
        query.join(
            "vehicles as twins",
            laravel::db::col("twins.id").eq(laravel::db::col("vehicles.id")),
        )
    }
}

fn app_with_a_self_joining_scope() -> Application {
    app_with_vehicles::<SelfJoiningScope>()
}

#[laravel::test(app = app_with_a_self_joining_scope)]
async fn sort_filter_and_search_qualify_their_columns(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let wifi = spatie_tags::Tags::new("en")?
        .find("Wi-Fi", Some("features"))
        .await?
        .expect("Wi-Fi is seeded");
    let mut failures = Vec::new();

    let checks: Vec<(String, Option<Vec<u64>>)> = vec![
        (
            "?sort=mileage&direction=asc".into(),
            Some(VEHICLE_IDS_BY_MILEAGE.to_vec()),
        ),
        ("?filter_status=maintenance".into(), Some(vec![4])),
        ("?filter_location_id=1".into(), Some(vec![2, 1])),
        ("?filter_fuel_type=ev".into(), Some(vec![9, 3])),
        (format!("?filter_feature={}", wifi.id), Some(vec![6, 2, 1])),
        (
            "?filter_available_from=2026-12-07&filter_available_to=2026-12-08&sort=mileage&direction=asc".into(),
            None,
        ),
        ("?search=audi&sort=mileage&direction=desc".into(), Some(vec![12, 7])),
    ];
    for (query, want) in checks {
        let path = format!("/admin/resources/vehicles{query}");
        let response = app
            .get(&path)
            .acting_as(&admin)
            .header("x-inertia", "true")
            .header("x-inertia-version", panel::asset_version())
            .await;
        if response.status() != 200 {
            let text = response.text();
            failures.push(format!(
                "{query} answered {}: {}",
                response.status(),
                text.split("<title>")
                    .nth(1)
                    .and_then(|rest| rest.split("</title>").next())
                    .unwrap_or(&text)
            ));
            continue;
        }
        let props: Value = serde_json::from_str::<Value>(&response.text()).expect("a page object")["props"].clone();
        if let Some(want) = want
            && row_ids(&props) != want
        {
            failures.push(format!("{query}: rows = {:?}, want {want:?}", row_ids(&props)));
        }
    }

    let relation_path = "/admin/resources/locations/1?vehicles_sort=mileage&vehicles_direction=asc&vehicles_search=a";
    let response = app
        .get(relation_path)
        .acting_as(&admin)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .header("x-inertia-partial-data", "relations.vehicles")
        .header("x-inertia-partial-component", "Panel/ResourceDetail")
        .await;
    if response.status() == 200 {
        let page: Value = serde_json::from_str(&response.text()).expect("a page object");
        let ids = row_ids(&page["props"]["relations"]["vehicles"]);
        if ids != [1, 2] {
            failures.push(format!("relation rows = {ids:?}, want lowest mileage first"));
        }
    } else {
        failures.push(format!("relation answered {}", response.status()));
    }

    for (lens, want) in [
        ("/admin/resources/vehicles/lenses/high-mileage", [10, 2]),
        (
            "/admin/resources/vehicles/lenses/high-mileage?sort=mileage&direction=asc",
            [2, 10],
        ),
    ] {
        let response = app
            .get(lens)
            .acting_as(&admin)
            .header("x-inertia", "true")
            .header("x-inertia-version", panel::asset_version())
            .await;
        if response.status() != 200 {
            failures.push(format!("{lens} answered {}", response.status()));
            continue;
        }
        let page: Value = serde_json::from_str(&response.text()).expect("a page object");
        let ids = row_ids(&page["props"]);
        if ids != want {
            failures.push(format!("{lens}: rows = {ids:?}, want {want:?}"));
        }
    }

    let response = app
        .get("/admin/resources/vehicles/export/csv?search=audi&sort=mileage&direction=asc")
        .acting_as(&admin)
        .await;
    if response.status() == 200 {
        let exported = exported_ids(
            &app,
            "/admin/resources/vehicles/export/csv?search=audi&sort=mileage&direction=asc",
        )
        .await?;
        if exported != [7, 12] {
            failures.push(format!(
                "exported ids = {exported:?}, want the Audis, lowest mileage first"
            ));
        }
    } else {
        failures.push(format!("export answered {}", response.status()));
    }

    assert!(failures.is_empty(), "{}", failures.join("\n"));
    Ok(())
}

#[laravel::test(app = app_with_sheets)]
async fn a_repeated_param_takes_its_first_value(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let mut failures = Vec::new();

    for (query, want) in [
        (
            "?sort=mileage&sort=year&direction=asc&direction=desc",
            VEHICLE_IDS_BY_MILEAGE.to_vec(),
        ),
        ("?search=audi&search=tesla", vec![12, 7]),
        ("?filter_status=maintenance&filter_status=out", vec![4]),
        ("?page=1&page=2", NEWEST_FIRST.to_vec()),
    ] {
        let ids = row_ids(&sorted_vehicles(&app, query).await?);
        if ids != want {
            failures.push(format!("{query}: rows = {ids:?}, want {want:?}"));
        }
    }

    let lens = row_ids(
        &page_at(
            &app,
            "/admin/resources/vehicles/lenses/high-mileage?sort=mileage&sort=year&direction=asc&direction=desc",
        )
        .await?,
    );
    if lens != [2, 10] {
        failures.push(format!("lens rows = {lens:?}, want lowest mileage first"));
    }
    let relation = row_ids(
        &relation_of(
            &app,
            "/admin/resources/locations/1?vehicles_sort=mileage&vehicles_sort=status&vehicles_direction=asc&vehicles_direction=desc",
            "vehicles",
        )
        .await?,
    );
    if relation != [1, 2] {
        failures.push(format!("relation rows = {relation:?}, want lowest mileage first"));
    }
    let exported = exported_ids(
        &app,
        "/admin/resources/vehicles/export/csv?sort=mileage&sort=year&direction=asc&direction=desc",
    )
    .await?;
    if exported != VEHICLE_IDS_BY_MILEAGE {
        failures.push(format!("exported ids = {exported:?}, want lowest mileage first"));
    }

    assert!(failures.is_empty(), "{}", failures.join("\n"));
    Ok(())
}

#[laravel::test(app = app_with_sheets)]
async fn a_tenant_sorts_only_their_own_rows(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = "coordinator@acme.test";
    let vehicles = "/admin/resources/vehicles";

    let descending = page_as(&app, coordinator, &format!("{vehicles}?sort=mileage&direction=desc")).await?;
    assert_eq!(
        row_ids(&descending),
        [2, 5, 4, 1, 3],
        "Acme's vehicles, highest mileage first"
    );
    assert_eq!(descending["pagination"]["total"], 5);

    let ascending = page_as(&app, coordinator, &format!("{vehicles}?sort=mileage&direction=asc")).await?;
    assert_eq!(
        row_ids(&ascending),
        [3, 1, 4, 5, 2],
        "Acme's vehicles, lowest mileage first"
    );

    let lens = page_as(
        &app,
        coordinator,
        &format!("{vehicles}/lenses/high-mileage?sort=mileage&direction=asc"),
    )
    .await?;
    assert_eq!(row_ids(&lens), [2], "only Acme's high-mileage vehicle, not Initech's");

    let exported = exported_ids_as(
        &app,
        coordinator,
        &format!("{vehicles}/export/csv?sort=mileage&direction=desc"),
    )
    .await?;
    assert_eq!(exported, [2, 5, 4, 1, 3], "Acme's vehicles, highest mileage first");
    Ok(())
}

/// The vehicle ids the MCP list tool answers with, for the admin.
async fn listed_ids(app: &Application) -> laravel::Result<Vec<u64>> {
    let admin = user("admin@fleet.test").await?;
    let token = panel::issue_token(&admin.id.to_string(), Some("0"), "Test").await?;
    let response = app
        .post("/admin/mcp")
        .header("authorization", format!("Bearer {token}"))
        .json(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": "vehicles_search", "arguments": {} },
        }))
        .await;
    assert_eq!(response.status(), 200, "{}", response.text());
    let answer: Value = response.json();

    Ok(answer["result"]["structuredContent"]["blocks"][0]["records"]
        .as_array()
        .unwrap_or_else(|| panic!("a records block: {answer}"))
        .iter()
        .filter_map(|record| record["id"].as_u64())
        .collect())
}

async fn global_search_ids(app: &Application, term: &str) -> laravel::Result<Vec<u64>> {
    let admin = user("admin@fleet.test").await?;
    let response = app.get(format!("/admin/search?q={term}")).acting_as(&admin).await;
    assert_eq!(response.status(), 200, "{}", response.text());
    let answer: Value = response.json();

    Ok(answer["groups"]
        .as_array()
        .expect("groups is a list")
        .iter()
        .find(|group| group["resource"]["key"] == "vehicles")
        .and_then(|group| group["results"].as_array())
        .map(|results| results.iter().filter_map(|result| result["id"].as_u64()).collect())
        .unwrap_or_default())
}

/// The demo's vehicles, ordered by make.
struct ByMake;

impl VehiclesVariant for ByMake {
    fn order_by() -> Vec<Order<Vehicle>> {
        vec![Order::asc(Vehicle::make)]
    }
}

/// The demo's vehicles, ordered by make, Z to A.
struct ByMakeDesc;

impl VehiclesVariant for ByMakeDesc {
    fn order_by() -> Vec<Order<Vehicle>> {
        vec![Order::desc(Vehicle::make)]
    }
}

/// The demo's vehicles, ordered by VIN, a field hidden from the index.
struct ByVin;

impl VehiclesVariant for ByVin {
    fn order_by() -> Vec<Order<Vehicle>> {
        vec![Order::asc(Vehicle::vin)]
    }
}

/// The demo's vehicles, ordered newest created first, a column with no field.
struct ByCreatedAt;

impl VehiclesVariant for ByCreatedAt {
    fn order_by() -> Vec<Order<Vehicle>> {
        vec![Order::desc(Vehicle::created_at)]
    }
}

/// The demo's vehicles, ordered oldest first.
struct OldestFirst;

impl VehiclesVariant for OldestFirst {
    fn order_by() -> Vec<Order<Vehicle>> {
        vec![Order::asc(Vehicle::id)]
    }
}

/// The demo's vehicles, ordered by mileage.
struct ByMileage;

impl VehiclesVariant for ByMileage {
    fn order_by() -> Vec<Order<Vehicle>> {
        vec![Order::asc(Vehicle::mileage)]
    }
}

/// Vehicles by mileage, with lenses that declare no order of their own.
struct ByMileageWithUnorderedLenses;

impl VehiclesVariant for ByMileageWithUnorderedLenses {
    fn order_by() -> Vec<Order<Vehicle>> {
        ByMileage::order_by()
    }

    fn lenses() -> Vec<Lens<Vehicle, User>> {
        VehiclesResource::lenses()
            .into_iter()
            .map(|lens| lens.order_by(Vec::new()))
            .collect()
    }
}

const BY_MAKE_IDS: [u64; 12] = [12, 7, 8, 4, 10, 6, 2, 11, 5, 1, 9, 3];

fn app_by_make() -> Application {
    app_with_vehicles::<ByMake>()
}

#[laravel::test(app = app_by_make)]
async fn a_resource_default_orders_its_index(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let page = sorted_vehicles(&app, "").await?;
    assert_eq!(row_ids(&page), BY_MAKE_IDS, "want by make, then newest first");
    assert_eq!(page["sort"], sort_prop("make", "asc", "Make", true, "make", "asc"));
    validate_against("resource-index", &page);

    let chosen = sorted_vehicles(&app, "?sort=mileage&direction=desc").await?;
    assert_eq!(
        row_ids(&chosen),
        reversed(&VEHICLE_IDS_BY_MILEAGE),
        "want highest mileage first"
    );
    assert_eq!(
        chosen["sort"],
        sort_prop("mileage", "desc", "Mileage", false, "make", "asc")
    );
    validate_against("resource-index", &chosen);

    let exported = exported_ids(&app, "/admin/resources/vehicles/export/csv").await?;
    assert_eq!(exported, BY_MAKE_IDS, "want the default order");

    assert_eq!(
        listed_ids(&app).await?,
        BY_MAKE_IDS,
        "the list tool follows the default"
    );
    let found = global_search_ids(&app, "flt").await?;
    assert_eq!(found, BY_MAKE_IDS[..5], "global search follows the default");
    Ok(())
}

fn app_by_vin() -> Application {
    app_with_vehicles::<ByVin>()
}

fn app_by_created_at() -> Application {
    app_with_vehicles::<ByCreatedAt>()
}

/// Spreads the seeded vehicles' `created_at` by mileage, so the newest created
/// has the highest mileage: an order unlike any by id.
async fn created_in_mileage_order() -> laravel::Result<()> {
    let start: Timestamp = "2026-01-01T00:00:00Z".parse().expect("a timestamp");
    for vehicle in Vehicle::query().get().await? {
        let created = start
            .checked_add(SignedDuration::from_mins(vehicle.mileage))
            .expect("a timestamp in range");
        Vehicle::query()
            .filter(Vehicle::id.eq(vehicle.id))
            .update()
            .created_at(created)
            .await?;
    }

    Ok(())
}

async fn assert_a_hidden_default_is_named(app: &Application, want: Value, rows: &[u64]) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    created_in_mileage_order().await?;

    let page = sorted_vehicles(app, "").await?;

    assert_eq!(row_ids(&page), rows);
    assert_eq!(page["sort"], want);
    for field in page["fields"].as_array().expect("fields is a list") {
        assert_ne!(
            field["attribute"], want["field"],
            "the test wants a column hidden from the index"
        );
    }
    validate_against("resource-index", &page);
    Ok(())
}

#[laravel::test(app = app_by_vin)]
async fn a_resource_default_on_a_field_hidden_from_the_index_is_named(app: Application) -> laravel::Result<()> {
    assert_a_hidden_default_is_named(
        &app,
        sort_prop("vin", "asc", "VIN", true, "vin", "asc"),
        &[2, 6, 10, 3, 9, 7, 12, 4, 8, 1, 5, 11],
    )
    .await
}

#[laravel::test(app = app_by_created_at)]
async fn a_resource_default_on_a_column_with_no_field_is_named(app: Application) -> laravel::Result<()> {
    assert_a_hidden_default_is_named(
        &app,
        sort_prop("created_at", "desc", "Created at", true, "created_at", "desc"),
        &reversed(&VEHICLE_IDS_BY_MILEAGE),
    )
    .await
}

fn app_oldest_first() -> Application {
    app_with_vehicles::<OldestFirst>()
}

#[laravel::test(app = app_oldest_first)]
async fn oldest_first_is_named_and_orders_by_id_once(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let page = sorted_vehicles(&app, "").await?;

    assert_eq!(row_ids(&page), reversed(&NEWEST_FIRST), "want oldest first");
    assert_eq!(page["sort"], sort_prop("id", "asc", "Oldest first", true, "id", "asc"));
    validate_against("resource-index", &page);
    Ok(())
}

fn app_by_mileage() -> Application {
    app_with_vehicles::<ByMileage>()
}

#[laravel::test(app = app_by_mileage)]
async fn a_lens_default_overrides_the_resource_default(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let lens = "/admin/resources/vehicles/lenses/high-mileage";

    let own = page_at(&app, lens).await?;
    assert_eq!(
        row_ids(&own),
        [10, 2],
        "want the lens's mileage desc, not the resource's mileage asc"
    );
    assert_eq!(
        own["sort"],
        sort_prop("mileage", "desc", "Mileage", true, "mileage", "desc")
    );
    validate_against("lens", &own);

    // License plates put 2 before 10: unlike the lens's mileage desc (10, 2)
    // and the tie a year sort would leave to the id tiebreak.
    let chosen = page_at(&app, &format!("{lens}?sort=license_plate&direction=asc")).await?;
    assert_eq!(row_ids(&chosen), [2, 10], "want by plate, overriding both defaults");
    assert_eq!(
        chosen["sort"],
        sort_prop("license_plate", "asc", "License plate", false, "mileage", "desc")
    );
    validate_against("lens", &chosen);
    Ok(())
}

fn app_by_mileage_with_an_unordered_lens() -> Application {
    app_with_vehicles::<ByMileageWithUnorderedLenses>()
}

#[laravel::test(app = app_by_mileage_with_an_unordered_lens)]
async fn a_lens_without_an_order_uses_the_resource_default(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let page = page_at(&app, "/admin/resources/vehicles/lenses/high-mileage").await?;

    assert_eq!(row_ids(&page), [2, 10], "want the resource's mileage asc");
    assert_eq!(
        page["sort"],
        sort_prop("mileage", "asc", "Mileage", true, "mileage", "asc")
    );
    validate_against("lens", &page);
    Ok(())
}

fn app_by_make_desc() -> Application {
    app_with_vehicles::<ByMakeDesc>()
}

#[laravel::test(app = app_by_make_desc)]
async fn a_relation_card_uses_the_related_default(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let location = "/admin/resources/locations/1";

    let plain = relation_of(&app, location, "vehicles").await?;
    assert_eq!(row_ids(&plain), [1, 2], "want Mercedes-Benz before Cadillac");
    assert_eq!(plain["sort"], sort_prop("make", "desc", "Make", true, "make", "desc"));
    validate_against(RELATION_INDEX_SCHEMA, &plain);

    let chosen = relation_of(
        &app,
        &format!("{location}?vehicles_sort=mileage&vehicles_direction=desc"),
        "vehicles",
    )
    .await?;
    assert_eq!(row_ids(&chosen), [2, 1], "want highest mileage first");
    assert_eq!(
        chosen["sort"],
        sort_prop("mileage", "desc", "Mileage", false, "make", "desc")
    );
    validate_against(RELATION_INDEX_SCHEMA, &chosen);
    Ok(())
}

/// The demo's vehicles ordered by location, the foreign key a location's
/// vehicles card hides.
struct ByLocation;

impl VehiclesVariant for ByLocation {
    fn order_by() -> Vec<Order<Vehicle>> {
        vec![Order::asc(Vehicle::location_id)]
    }
}

/// The demo's vehicles ordered by location, then by mileage.
struct ByLocationThenMileage;

impl VehiclesVariant for ByLocationThenMileage {
    fn order_by() -> Vec<Order<Vehicle>> {
        vec![Order::asc(Vehicle::location_id), Order::asc(Vehicle::mileage)]
    }
}

fn app_by_location() -> Application {
    app_with_vehicles::<ByLocation>()
}

fn app_by_location_then_mileage() -> Application {
    app_with_vehicles::<ByLocationThenMileage>()
}

/// A relation card hides its foreign key, and every row has the same value in
/// it, so a default on that column would name an order that does nothing. The
/// card skips it for newest first.
#[laravel::test(app = app_by_location)]
async fn a_relation_card_skips_a_default_on_its_foreign_key(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let card = relation_of(&app, "/admin/resources/locations/1", "vehicles").await?;

    assert_eq!(row_ids(&card), [2, 1], "want newest first");
    assert_eq!(
        card["sort"],
        sort_prop("id", "desc", "Newest first", true, "id", "desc")
    );
    validate_against(RELATION_INDEX_SCHEMA, &card);
    Ok(())
}

/// After skipping the foreign key, the card follows the next default column.
#[laravel::test(app = app_by_location_then_mileage)]
async fn a_relation_card_skips_its_foreign_key_for_the_next_default(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let card = relation_of(&app, "/admin/resources/locations/1", "vehicles").await?;

    assert_eq!(row_ids(&card), [1, 2], "want lowest mileage first");
    assert_eq!(
        card["sort"],
        sort_prop("mileage", "asc", "Mileage", true, "mileage", "asc")
    );
    validate_against(RELATION_INDEX_SCHEMA, &card);
    Ok(())
}

/// A change to the demo's unavailabilities resource, for one test's panel.
trait UnavailabilitiesVariant: Send + Sync + 'static {
    fn order_by() -> Vec<Order<Unavailability>>;
}

/// The demo's unavailabilities with a variant's default order. Every other
/// trait item forwards to the demo's resource.
struct Unavailabilities<V>(PhantomData<fn() -> V>);

impl<V: UnavailabilitiesVariant> Resource for Unavailabilities<V> {
    type Model = Unavailability;
    type User = User;

    const KEY: &'static str = UnavailabilitiesResource::KEY;
    const LABEL: &'static str = UnavailabilitiesResource::LABEL;
    const NAME: &'static str = UnavailabilitiesResource::NAME;
    const GLOBALLY_SEARCHABLE: bool = UnavailabilitiesResource::GLOBALLY_SEARCHABLE;
    const GROUP: Option<&'static str> = UnavailabilitiesResource::GROUP;
    const ICON: Option<&'static str> = UnavailabilitiesResource::ICON;
    const ADMIN: bool = UnavailabilitiesResource::ADMIN;
    const LIVE: bool = UnavailabilitiesResource::LIVE;

    fn fields() -> Vec<Field<Unavailability, User>> {
        UnavailabilitiesResource::fields()
    }

    fn order_by() -> Vec<Order<Unavailability>> {
        V::order_by()
    }

    fn query() -> Builder<Unavailability> {
        UnavailabilitiesResource::query()
    }

    fn record_id(unavailability: &Unavailability) -> u64 {
        unavailability.id
    }

    fn title(unavailability: &Unavailability) -> String {
        UnavailabilitiesResource::title(unavailability)
    }

    async fn scope(user: &User, query: Builder<Unavailability>) -> laravel::Result<Builder<Unavailability>> {
        UnavailabilitiesResource::scope(user, query).await
    }

    async fn view_any(user: &User) -> laravel::Result<Access> {
        UnavailabilitiesResource::view_any(user).await
    }

    async fn create(user: &User) -> laravel::Result<Access> {
        UnavailabilitiesResource::create(user).await
    }

    async fn update(user: &User, unavailability: &Unavailability) -> laravel::Result<Access> {
        UnavailabilitiesResource::update(user, unavailability).await
    }

    async fn delete(user: &User, unavailability: &Unavailability) -> laravel::Result<Access> {
        UnavailabilitiesResource::delete(user, unavailability).await
    }

    async fn view(user: &User, unavailability: &Unavailability) -> laravel::Result<Access> {
        UnavailabilitiesResource::view(user, unavailability).await
    }
}

/// The demo's unavailabilities ordered by their morph type column.
struct ByUnavailableType;

impl UnavailabilitiesVariant for ByUnavailableType {
    fn order_by() -> Vec<Order<Unavailability>> {
        vec![Order::asc(Unavailability::unavailable_type)]
    }
}

/// The demo's unavailabilities ordered by morph type, then by start.
struct ByUnavailableTypeThenStart;

impl UnavailabilitiesVariant for ByUnavailableTypeThenStart {
    fn order_by() -> Vec<Order<Unavailability>> {
        vec![
            Order::asc(Unavailability::unavailable_type),
            Order::asc(Unavailability::starts_at),
        ]
    }
}

/// The demo's unavailabilities ordered by their morph id column.
struct ByUnavailableId;

impl UnavailabilitiesVariant for ByUnavailableId {
    fn order_by() -> Vec<Order<Unavailability>> {
        vec![Order::asc(Unavailability::unavailable_id)]
    }
}

/// The demo's vehicles, whose unavailabilities card reads the variant.
struct VehiclesWithUnavailabilities<V>(PhantomData<fn() -> V>);

impl<V: UnavailabilitiesVariant> VehiclesVariant for VehiclesWithUnavailabilities<V> {
    fn fields() -> Vec<Field<Vehicle, User>> {
        VehiclesResource::fields()
            .into_iter()
            .map(|field| match field.attribute {
                "unavailabilities" => {
                    Field::morph_many::<Unavailabilities<V>>("Unavailabilities", "unavailable").tab("Bookings")
                }
                _ => field,
            })
            .collect()
    }
}

fn app_by_unavailable_type() -> Application {
    app_with_vehicles::<VehiclesWithUnavailabilities<ByUnavailableType>>()
}

fn app_by_unavailable_type_then_start() -> Application {
    app_with_vehicles::<VehiclesWithUnavailabilities<ByUnavailableTypeThenStart>>()
}

fn app_by_unavailable_id() -> Application {
    app_with_vehicles::<VehiclesWithUnavailabilities<ByUnavailableId>>()
}

/// A morph-many card's id column holds the parent's id on every row, so a
/// default on it is skipped for newest first too.
#[laravel::test(app = app_by_unavailable_id)]
async fn a_morph_many_card_skips_a_default_on_its_id_column(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let card = relation_of(&app, "/admin/resources/vehicles/4", "unavailabilities").await?;

    assert_eq!(row_ids(&card), [1]);
    assert_eq!(
        card["sort"],
        sort_prop("id", "desc", "Newest first", true, "id", "desc")
    );
    validate_against(RELATION_INDEX_SCHEMA, &card);
    Ok(())
}

/// A morph-many card filters on its type column, so every row has the same
/// type and a default on it names an order that does nothing. The card skips
/// it for newest first.
#[laravel::test(app = app_by_unavailable_type)]
async fn a_morph_many_card_skips_a_default_on_its_type_column(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let card = relation_of(&app, "/admin/resources/vehicles/4", "unavailabilities").await?;

    assert_eq!(row_ids(&card), [1]);
    assert_eq!(
        card["sort"],
        sort_prop("id", "desc", "Newest first", true, "id", "desc")
    );
    validate_against(RELATION_INDEX_SCHEMA, &card);
    Ok(())
}

/// After skipping the type column, the card follows the next default column.
#[laravel::test(app = app_by_unavailable_type_then_start)]
async fn a_morph_many_card_skips_its_type_column_for_the_next_default(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let card = relation_of(&app, "/admin/resources/vehicles/4", "unavailabilities").await?;

    assert_eq!(row_ids(&card), [1]);
    assert_eq!(
        card["sort"],
        sort_prop("starts_at", "asc", "Starts", true, "starts_at", "asc")
    );
    validate_against(RELATION_INDEX_SCHEMA, &card);
    Ok(())
}

/// A column the vehicles table doesn't have. Rust's typed columns rule this
/// out in real code; the boot check still guards it.
const ODOMETER: laravel::model::Column<Vehicle, i64> = laravel::model::Column::__new(
    "vehicles",
    "odometer",
    |vehicle| &vehicle.mileage,
    |vehicle| &mut vehicle.mileage,
);

struct BadResourceOrder;

impl VehiclesVariant for BadResourceOrder {
    fn order_by() -> Vec<Order<Vehicle>> {
        vec![Order::asc(ODOMETER)]
    }
}

struct BadLensOrder;

impl VehiclesVariant for BadLensOrder {
    fn lenses() -> Vec<Lens<Vehicle, User>> {
        VehiclesResource::lenses()
            .into_iter()
            .map(|lens| lens.order_by(vec![Order::desc(ODOMETER)]))
            .collect()
    }
}

fn app_with_a_bad_resource_order() -> Application {
    app_with_vehicles::<BadResourceOrder>()
}

#[laravel::test(app = app_with_a_bad_resource_order)]
#[should_panic(expected = r#"panel: "vehicles" orders by "odometer", which isn't a column"#)]
async fn a_bad_resource_order_fails_boot(_app: Application) {}

fn app_with_a_bad_lens_order() -> Application {
    app_with_vehicles::<BadLensOrder>()
}

#[laravel::test(app = app_with_a_bad_lens_order)]
#[should_panic(expected = r#"panel: lens "high-mileage" on "vehicles" orders by "odometer", which isn't a column"#)]
async fn a_bad_lens_order_fails_boot(_app: Application) {}

#[test]
fn the_demo_orders_boot() {
    panel::Erased::<VehiclesResource>::default()
        .validate()
        .expect("the demo boots");
}

struct Unchanged;

impl VehiclesVariant for Unchanged {}

fn app_with_unchanged_vehicles() -> Application {
    app_with_vehicles::<Unchanged>()
}

#[laravel::test(app = app_with_unchanged_vehicles)]
async fn the_test_variants_keep_the_demo_resources_settings(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let props = sorted_vehicles(&app, "").await?;

    let entry = |key: &str| {
        props["navigation"]
            .as_array()
            .expect("navigation is a list")
            .iter()
            .find(|entry| entry["key"] == key)
            .cloned()
            .unwrap_or_else(|| panic!("no {key} entry"))
    };
    for (key, group, icon) in [("vehicles", "Fleet", "car"), ("locations", "Fleet", "map-pin")] {
        let entry = entry(key);
        assert_eq!(
            (entry["group"].clone(), entry["icon"].clone()),
            (json!(group), json!(icon)),
            "{key}"
        );
    }
    let lenses: Vec<&str> = props["lenses"]
        .as_array()
        .expect("lenses is a list")
        .iter()
        .filter_map(|lens| lens["key"].as_str())
        .collect();
    assert_eq!(lenses, ["high-mileage"], "the index links the demo's lenses");
    assert_eq!(
        global_search_ids(&app, "flt").await?,
        NEWEST_FIRST[..5],
        "vehicles stay globally searchable"
    );
    Ok(())
}

#[model]
pub struct Label {
    #[key]
    pub code: u64,
    pub name: String,
}

/// A resource whose model has no `id` column.
struct Labels;

impl Resource for Labels {
    type Model = Label;
    type User = User;

    const KEY: &'static str = "labels";
    const LABEL: &'static str = "Labels";
    const NAME: &'static str = "Label";

    fn fields() -> Vec<Field<Label, User>> {
        vec![Field::text("Name", Label::name)]
    }

    fn query() -> Builder<Label> {
        Label::query()
    }

    fn record_id(label: &Label) -> u64 {
        label.code
    }

    async fn view_any(_: &User) -> laravel::Result<Access> {
        Ok(Access::allow())
    }

    async fn create(_: &User) -> laravel::Result<Access> {
        Ok(Access::allow())
    }

    async fn view(_: &User, _: &Label) -> laravel::Result<Access> {
        Ok(Access::allow())
    }

    async fn update(_: &User, _: &Label) -> laravel::Result<Access> {
        Ok(Access::allow())
    }

    async fn delete(_: &User, _: &Label) -> laravel::Result<Access> {
        Ok(Access::allow())
    }
}

fn app_with_a_resource_without_an_id() -> Application {
    app::testing::configure_with(app::panel().resource::<Labels>()).create()
}

#[laravel::test(app = app_with_a_resource_without_an_id)]
#[should_panic(expected = r#"panel: "labels" needs an id column"#)]
async fn a_resource_without_an_id_column_fails_boot(_app: Application) {}
