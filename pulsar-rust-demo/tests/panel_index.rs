use laravel::db::Values;
use laravel::testing::prelude::*;
use panel::Resource;
use serde_json::Value;

use app::admin::{DriversResource, VehiclesResource};
use app::models::{User, Vehicle};
use app::seeders;

const ACME_LOCATIONS: [u64; 3] = [1, 2, 3];
const GLOBEX_VEHICLE: u64 = 6;

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

fn page_props(body: &str) -> Value {
    let page: Value = serde_json::from_str(body).expect("the Inertia visit returns a page object");

    page["props"].clone()
}

async fn visit(app: &Application, user: &User, path: &str) -> laravel::testing::TestResponse {
    app.get(path)
        .acting_as(user)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await
}

fn rows_of(props: &Value) -> Vec<Value> {
    props["rows"].as_array().cloned().expect("rows is a list")
}

fn validate_against(schema: &str, props: &Value) {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
    let mut child = std::process::Command::new("node")
        .arg(format!("{root}/scripts/validate-protocol.cjs"))
        .arg(root)
        .arg(schema)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("node runs the protocol validator");
    use std::io::Write;
    child
        .stdin
        .take()
        .expect("stdin is piped")
        .write_all(props.to_string().as_bytes())
        .expect("the props are written");
    let output = child.wait_with_output().expect("the validator finishes");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));

    let result: Value = serde_json::from_slice(&output.stdout).expect("the validator prints JSON");
    assert_eq!(result["ok"], true, "props do not match {schema}: {}", result["errors"]);
}

#[laravel::test]
async fn index_lists_vehicles_newest_first(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let props = page_props(&visit(&app, &admin, "/admin/resources/vehicles").await.text());

    assert_eq!(rows_of(&props)[0]["id"], 12);
    assert_eq!(
        props["pagination"],
        serde_json::json!({ "page": 1, "per_page": 25, "total": 12, "last_page": 1 })
    );
    let attributes: Vec<&str> = props["fields"]
        .as_array()
        .expect("fields is a list")
        .iter()
        .filter_map(|field| field["attribute"].as_str())
        .collect();
    assert!(!attributes.contains(&"vin"), "the VIN is hidden from the index");
    Ok(())
}

#[laravel::test]
async fn company_admin_sees_only_their_companys_vehicles(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = user("coordinator@acme.test").await?;

    let acme_vehicles = Vehicle::query()
        .filter(Vehicle::location_id.is_in(ACME_LOCATIONS.to_vec()))
        .count()
        .await?;
    let props = page_props(&visit(&app, &coordinator, "/admin/resources/vehicles").await.text());

    assert_eq!(props["pagination"]["total"], acme_vehicles);
    for row in rows_of(&props) {
        let location = row["values"]["location_id"]["id"].as_u64().expect("a location id");
        assert!(
            ACME_LOCATIONS.contains(&location),
            "vehicle {} is not at an Acme location",
            row["id"]
        );
    }
    Ok(())
}

#[laravel::test]
async fn search_matches_plate(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let props = page_props(
        &visit(&app, &admin, "/admin/resources/vehicles?search=FLT-0001")
            .await
            .text(),
    );

    let rows = rows_of(&props);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["id"], 1);
    Ok(())
}

#[laravel::test]
async fn search_treats_wildcards_literally(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    for term in ["%25", "_"] {
        let props = page_props(
            &visit(&app, &admin, &format!("/admin/resources/vehicles?search={term}"))
                .await
                .text(),
        );
        assert!(
            rows_of(&props).is_empty(),
            "search {term} matched rows; it must match literally"
        );
    }
    Ok(())
}

#[laravel::test]
async fn search_matches_wildcards_and_the_escape_literally(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    for (id, name) in [
        (1_u64, "S-Class 50% off"),
        (2, "Escalade_V"),
        (3, "Model S!"),
        (4, r"7 Series \ M"),
    ] {
        Vehicle::query()
            .filter(Vehicle::id.eq(id))
            .update_values(Values::new().set("model", name))
            .await?;
    }

    for (term, encoded, want) in [
        ("%", "%25", 1_u64),
        ("_", "_", 2),
        ("!", "%21", 3),
        (r"\", "%5C", 4),
        ("0%", "0%25", 1),
        ("e_v", "e_v", 2),
    ] {
        let props = page_props(
            &visit(&app, &admin, &format!("/admin/resources/vehicles?search={encoded}"))
                .await
                .text(),
        );
        let ids: Vec<u64> = rows_of(&props).iter().filter_map(|row| row["id"].as_u64()).collect();
        assert_eq!(ids, [want], "search {term:?}");
    }
    Ok(())
}

#[laravel::test]
async fn page_parameter_is_forgiving(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    for query in ["0", "-3", "abc"] {
        let props = page_props(
            &visit(&app, &admin, &format!("/admin/resources/vehicles?page={query}"))
                .await
                .text(),
        );
        assert_eq!(rows_of(&props).len(), 12, "page={query} should show page 1");
        assert_eq!(props["pagination"]["page"], 1);
    }

    let props = page_props(&visit(&app, &admin, "/admin/resources/vehicles?page=999").await.text());
    assert!(rows_of(&props).is_empty());
    assert_eq!(props["pagination"]["page"], 999);
    Ok(())
}

#[laravel::test]
async fn detail_shows_vehicle(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let props = page_props(&visit(&app, &admin, "/admin/resources/vehicles/1").await.text());

    let record = &props["record"];
    assert_eq!(record["values"]["license_plate"], "FLT-0001");
    assert_eq!(record["values"]["mileage"], 8250);
    let updated = record["values"]["updated_at"]
        .as_str()
        .expect("updated_at is a timestamp");
    assert!(
        updated.ends_with('Z') && updated.len() == 20,
        "{updated} is not a UTC timestamp"
    );
    assert_eq!(record["can"]["delete"], false, "vehicle 1 has reservations");
    Ok(())
}

#[laravel::test]
async fn detail_of_another_companys_vehicle_is_not_found(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = user("coordinator@acme.test").await?;

    visit(
        &app,
        &coordinator,
        &format!("/admin/resources/vehicles/{GLOBEX_VEHICLE}"),
    )
    .await
    .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn unknown_resource_is_not_found(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    visit(&app, &admin, "/admin/resources/planes").await.assert_not_found();
    Ok(())
}

#[laravel::test]
async fn index_and_detail_match_schemas(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let index = page_props(&visit(&app, &admin, "/admin/resources/vehicles").await.text());
    validate_against("resource-index", &index);

    let detail = page_props(&visit(&app, &admin, "/admin/resources/vehicles/1").await.text());
    validate_against("resource-detail", &detail);
    Ok(())
}

#[laravel::test]
async fn navigation_lists_resources_for_admins(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let props = page_props(&visit(&app, &admin, "/admin/resources/vehicles").await.text());

    let keys: Vec<&str> = props["navigation"]
        .as_array()
        .expect("navigation")
        .iter()
        .filter(|item| item["section"] != "dashboards")
        .map(|item| item["key"].as_str().unwrap_or_default())
        .collect();

    assert_eq!(
        keys,
        [
            VehiclesResource::KEY,
            "companies",
            DriversResource::KEY,
            "locations",
            "reservations",
            "unavailabilities",
            "users",
            "activity",
            "roles",
            "permissions",
        ]
    );
    Ok(())
}

#[laravel::test]
async fn long_lists_split_into_pages(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    for index in 0..30 {
        laravel::model::create!(Vehicle {
            location_id: 1,
            year: 2024,
            make: "Volvo",
            model: "XC90",
            vin: format!("BULK{index:013}"),
            license_plate: format!("BULK-{index:04}"),
            fuel_type: "gas",
            color: "#1e3a8a",
            mileage: 1,
            seats: 5,
            status: "available",
        })
        .await?;
    }

    let first = page_props(&visit(&app, &admin, "/admin/resources/vehicles").await.text());
    assert_eq!(rows_of(&first).len(), 25);
    assert_eq!(
        first["pagination"],
        serde_json::json!({ "page": 1, "per_page": 25, "total": 42, "last_page": 2 })
    );

    let second = page_props(&visit(&app, &admin, "/admin/resources/vehicles?page=2").await.text());
    assert_eq!(rows_of(&second).len(), 17);
    let mut seen: Vec<Value> = rows_of(&first)
        .iter()
        .chain(rows_of(&second).iter())
        .map(|row| row["id"].clone())
        .collect();
    seen.sort_by_key(|id| id.as_u64());
    seen.dedup();
    assert_eq!(
        seen.len(),
        42,
        "every vehicle appears exactly once across the two pages"
    );
    Ok(())
}
