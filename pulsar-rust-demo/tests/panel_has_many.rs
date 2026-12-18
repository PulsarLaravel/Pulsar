use laravel::testing::prelude::*;
use serde_json::{Value, json};

use app::models::{User, Vehicle};
use app::seeders;

const GLOBEX_LOCATION: u64 = 4;

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

async fn page(app: &Application, user: &User, path: &str) -> Value {
    let response = app
        .get(path)
        .acting_as(user)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;

    serde_json::from_str(&response.text()).expect("the Inertia visit returns a page object")
}

async fn relation(app: &Application, user: &User, path: &str, name: &str) -> Value {
    let response = app
        .get(path)
        .acting_as(user)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .header("x-inertia-partial-data", format!("relations.{name}"))
        .header("x-inertia-partial-component", "Panel/ResourceDetail")
        .await;
    assert_eq!(response.status(), 200, "{path} for relation {name}");
    let page: Value = serde_json::from_str(&response.text()).expect("a page object");

    page["props"]["relations"][name].clone()
}

fn row_ids(payload: &Value) -> Vec<u64> {
    payload["rows"]
        .as_array()
        .expect("a relation has rows")
        .iter()
        .filter_map(|row| row["id"].as_u64())
        .collect()
}

fn location_descriptor(page: &Value) -> Value {
    page["props"]["fields"]
        .as_array()
        .and_then(|fields| fields.iter().find(|field| field["attribute"] == "location_id"))
        .cloned()
        .expect("the form has a location field")
}

#[laravel::test]
async fn location_detail_defers_its_relations(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let page = page(&app, &admin, "/admin/resources/locations/1").await;

    let loaded = page["props"]["relations"]
        .as_object()
        .map(|relations| relations.len())
        .unwrap_or(0);
    assert_eq!(loaded, 0, "relations must load after the first render");
    let mut deferred: Vec<&str> = page["deferredProps"]
        .as_object()
        .expect("the page lists deferred props")
        .values()
        .flat_map(|props| props.as_array().into_iter().flatten())
        .filter_map(Value::as_str)
        .collect();
    deferred.sort();
    assert_eq!(
        deferred,
        ["relations.activity", "relations.drivers", "relations.vehicles"]
    );
    Ok(())
}

#[laravel::test]
async fn location_vehicles_relation_lists_its_vehicles(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let vehicles = relation(&app, &admin, "/admin/resources/locations/1", "vehicles").await;

    assert_eq!(row_ids(&vehicles), [2, 1]);
    let attributes: Vec<&Value> = vehicles["fields"]
        .as_array()
        .expect("fields")
        .iter()
        .map(|field| &field["attribute"])
        .collect();
    assert!(!attributes.contains(&&json!("location_id")));
    for row in vehicles["rows"].as_array().expect("rows") {
        assert!(row["values"].get("location_id").is_none());
    }
    assert_eq!(
        vehicles["create_href"],
        "/admin/resources/vehicles/new?via=locations&via_id=1"
    );
    Ok(())
}

#[laravel::test]
async fn relation_search_and_paging(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    for index in 0..12u64 {
        laravel::model::create!(Vehicle {
            location_id: 1,
            year: 2024,
            make: "Volvo",
            model: "XC90",
            vin: format!("REL{index:014}"),
            license_plate: format!("REL-{index:04}"),
            color: "#1e3a8a",
            mileage: 1,
            fuel_type: "gas",
            seats: 5,
            status: "available",
        })
        .await?;
    }

    let second = relation(&app, &admin, "/admin/resources/locations/1?vehicles_page=2", "vehicles").await;
    assert_eq!(row_ids(&second).len(), 4);
    assert_eq!(second["pagination"]["last_page"], 2);
    assert_eq!(second["pagination"]["per_page"], 10);
    let searched = relation(
        &app,
        &admin,
        "/admin/resources/locations/1?vehicles_search=FLT-0002",
        "vehicles",
    )
    .await;
    assert_eq!(row_ids(&searched), [2]);
    for page in ["abc", "0", "999"] {
        relation(
            &app,
            &admin,
            &format!("/admin/resources/locations/1?vehicles_page={page}"),
            "vehicles",
        )
        .await;
    }
    let wildcard = relation(
        &app,
        &admin,
        "/admin/resources/locations/1?vehicles_search=%25",
        "vehicles",
    )
    .await;
    assert!(row_ids(&wildcard).is_empty());
    Ok(())
}

#[laravel::test]
async fn relation_hides_create_when_not_allowed(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let coordinator = user("coordinator@acme.test").await?;

    let for_admin = relation(&app, &admin, "/admin/resources/companies/1", "locations").await;
    let for_coordinator = relation(&app, &coordinator, "/admin/resources/companies/1", "locations").await;

    assert_eq!(
        for_admin["create_href"],
        "/admin/resources/locations/new?via=companies&via_id=1"
    );
    assert_eq!(for_coordinator["create_href"], Value::Null);
    Ok(())
}

#[laravel::test]
async fn create_from_parent_locks_the_location(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let page = page(&app, &admin, "/admin/resources/vehicles/new?via=locations&via_id=1").await;

    assert_eq!(page["props"]["values"]["location_id"], 1);
    assert_eq!(location_descriptor(&page)["locked"], true);
    Ok(())
}

#[laravel::test]
async fn create_from_parent_reads_the_first_of_a_repeated_via(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let page = page(
        &app,
        &admin,
        "/admin/resources/vehicles/new?via=locations&via_id=1&via=companies&via_id=2",
    )
    .await;

    assert_eq!(page["props"]["values"]["location_id"], 1);
    assert_eq!(location_descriptor(&page)["locked"], true);
    Ok(())
}

#[laravel::test]
async fn tampered_via_is_ignored(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = user("coordinator@acme.test").await?;

    let page = page(
        &app,
        &coordinator,
        "/admin/resources/vehicles/new?via=locations&via_id=4",
    )
    .await;

    assert_eq!(page["props"]["values"]["location_id"], Value::Null);
    assert!(location_descriptor(&page).get("locked").is_none());
    app.post("/admin/resources/vehicles")
        .acting_as(&coordinator)
        .json(json!({
            "year": 2024, "make": "Volvo", "model": "XC90", "vin": "VIA00000000000001", "license_plate": "VIA-0001",
            "location_id": GLOBEX_LOCATION, "color": "#1e3a8a", "mileage": 1, "fuel_type": "gas", "seats": 5,
        }))
        .await
        .assert_invalid_messages(&[("location_id", "The selected location is invalid.")]);
    Ok(())
}
