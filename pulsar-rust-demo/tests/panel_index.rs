use laravel::testing::prelude::*;
use panel::Resource;
use serde_json::Value;

use app::admin::{CarsResource, DriversResource};
use app::models::{Car, User};
use app::seeders;

const ACME_LOCATIONS: [u64; 3] = [1, 2, 3];
const GLOBEX_CAR: u64 = 6;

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
async fn index_lists_cars_newest_first(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let props = page_props(&visit(&app, &admin, "/admin/resources/cars").await.text());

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
async fn company_admin_sees_only_their_companys_cars(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = user("coordinator@acme.test").await?;

    let acme_cars = Car::query()
        .filter(Car::location_id.is_in(ACME_LOCATIONS.to_vec()))
        .count()
        .await?;
    let props = page_props(&visit(&app, &coordinator, "/admin/resources/cars").await.text());

    assert_eq!(props["pagination"]["total"], acme_cars);
    for row in rows_of(&props) {
        let location = row["values"]["location_id"]["id"].as_u64().expect("a location id");
        assert!(
            ACME_LOCATIONS.contains(&location),
            "car {} is not at an Acme location",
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
        &visit(&app, &admin, "/admin/resources/cars?search=FLT-0001")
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
            &visit(&app, &admin, &format!("/admin/resources/cars?search={term}"))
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
async fn page_parameter_is_forgiving(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    for query in ["0", "-3", "abc"] {
        let props = page_props(
            &visit(&app, &admin, &format!("/admin/resources/cars?page={query}"))
                .await
                .text(),
        );
        assert_eq!(rows_of(&props).len(), 12, "page={query} should show page 1");
        assert_eq!(props["pagination"]["page"], 1);
    }

    let props = page_props(&visit(&app, &admin, "/admin/resources/cars?page=999").await.text());
    assert!(rows_of(&props).is_empty());
    assert_eq!(props["pagination"]["page"], 999);
    Ok(())
}

#[laravel::test]
async fn detail_shows_car(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let props = page_props(&visit(&app, &admin, "/admin/resources/cars/1").await.text());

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
    assert_eq!(record["can"]["delete"], false, "car 1 has reservations");
    Ok(())
}

#[laravel::test]
async fn detail_of_another_companys_car_is_not_found(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = user("coordinator@acme.test").await?;

    visit(&app, &coordinator, &format!("/admin/resources/cars/{GLOBEX_CAR}"))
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

    let index = page_props(&visit(&app, &admin, "/admin/resources/cars").await.text());
    validate_against("resource-index", &index);

    let detail = page_props(&visit(&app, &admin, "/admin/resources/cars/1").await.text());
    validate_against("resource-detail", &detail);
    Ok(())
}

#[laravel::test]
async fn navigation_lists_resources_for_admins(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let props = page_props(&visit(&app, &admin, "/admin/resources/cars").await.text());

    assert_eq!(
        props["navigation"],
        serde_json::json!([
            { "key": CarsResource::KEY, "label": "Cars", "href": "/admin/resources/cars" },
            { "key": "companies", "label": "Companies", "href": "/admin/resources/companies" },
            { "key": DriversResource::KEY, "label": "Drivers", "href": "/admin/resources/drivers" },
            { "key": "locations", "label": "Locations", "href": "/admin/resources/locations" },
            { "key": "reservations", "label": "Reservations", "href": "/admin/resources/reservations" },
            { "key": "unavailabilities", "label": "Unavailabilities", "href": "/admin/resources/unavailabilities" },
            { "key": "users", "label": "Users", "href": "/admin/resources/users" },
            { "key": "activity", "label": "Activity", "href": "/admin/resources/activity" },
            { "key": "roles", "label": "Roles", "href": "/admin/resources/roles" },
            { "key": "permissions", "label": "Permissions", "href": "/admin/resources/permissions" },
        ])
    );
    Ok(())
}

#[laravel::test]
async fn long_lists_split_into_pages(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    for index in 0..30 {
        laravel::model::create!(Car {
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

    let first = page_props(&visit(&app, &admin, "/admin/resources/cars").await.text());
    assert_eq!(rows_of(&first).len(), 25);
    assert_eq!(
        first["pagination"],
        serde_json::json!({ "page": 1, "per_page": 25, "total": 42, "last_page": 2 })
    );

    let second = page_props(&visit(&app, &admin, "/admin/resources/cars?page=2").await.text());
    assert_eq!(rows_of(&second).len(), 17);
    let mut seen: Vec<Value> = rows_of(&first)
        .iter()
        .chain(rows_of(&second).iter())
        .map(|row| row["id"].clone())
        .collect();
    seen.sort_by_key(|id| id.as_u64());
    seen.dedup();
    assert_eq!(seen.len(), 42, "every car appears exactly once across the two pages");
    Ok(())
}
