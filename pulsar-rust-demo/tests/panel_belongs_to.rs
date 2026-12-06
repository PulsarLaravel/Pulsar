use laravel::testing::prelude::*;
use serde_json::{Value, json};

use app::models::User;
use app::seeders;

const GLOBEX_LOCATION: u64 = 4;

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

async fn props(app: &Application, user: &User, path: &str) -> Value {
    let response = app
        .get(path)
        .acting_as(user)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;
    let page: Value = serde_json::from_str(&response.text()).expect("the Inertia visit returns a page object");

    page["props"].clone()
}

fn new_vehicle(vin: &str, plate: &str, location: u64) -> Value {
    json!({
        "year": 2024, "make": "Volvo", "model": "XC90", "vin": vin, "license_plate": plate,
        "location_id": location, "color": "#1e3a8a", "mileage": 120, "fuel_type": "hybrid", "seats": 7,
    })
}

#[laravel::test]
async fn vehicle_index_shows_location_title_and_link(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let props = props(&app, &admin, "/admin/resources/vehicles").await;
    let row = props["rows"]
        .as_array()
        .and_then(|rows| rows.iter().find(|row| row["id"] == 1))
        .expect("vehicle 1 is on the first page");

    assert_eq!(
        row["values"]["location_id"],
        json!({ "id": 1, "title": "Acme O'Hare Garage", "href": "/admin/resources/locations/1" })
    );
    Ok(())
}

#[laravel::test]
async fn vehicle_form_offers_only_the_coordinators_locations(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = user("coordinator@acme.test").await?;

    let props = props(&app, &coordinator, "/admin/resources/vehicles/new").await;
    let field = props["fields"]
        .as_array()
        .and_then(|fields| fields.iter().find(|field| field["attribute"] == "location_id"))
        .expect("the form has a location field");

    assert_eq!(field["component"], "belongs_to");
    assert_eq!(field["resource"], "locations");
    let labels: Vec<&str> = field["options"]
        .as_array()
        .expect("a belongs_to form field has options")
        .iter()
        .filter_map(|option| option["label"].as_str())
        .collect();
    assert_eq!(labels, ["Acme JFK Garage", "Acme Loop Garage", "Acme O'Hare Garage"]);
    Ok(())
}

#[laravel::test]
async fn store_refuses_a_location_outside_scope(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = user("coordinator@acme.test").await?;
    let admin = user("admin@fleet.test").await?;

    app.post("/admin/resources/vehicles")
        .acting_as(&coordinator)
        .json(new_vehicle("VOLVO000000000101", "NEW-0101", GLOBEX_LOCATION))
        .await
        .assert_invalid_messages(&[("location_id", "The selected location is invalid.")]);
    app.post("/admin/resources/vehicles")
        .acting_as(&admin)
        .json(new_vehicle("VOLVO000000000102", "NEW-0102", 999))
        .await
        .assert_invalid_messages(&[("location_id", "The selected location is invalid.")]);
    Ok(())
}

#[laravel::test]
async fn location_detail_shows_its_company(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let props = props(&app, &admin, "/admin/resources/locations/1").await;

    assert_eq!(props["record"]["title"], "Acme O'Hare Garage");
    assert_eq!(
        props["record"]["values"]["company_id"],
        json!({ "id": 1, "title": "Acme Holdings", "href": "/admin/resources/companies/1" })
    );
    Ok(())
}

#[laravel::test]
async fn company_admin_sees_only_their_company(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = user("coordinator@acme.test").await?;

    app.get("/admin/resources/companies/2")
        .acting_as(&coordinator)
        .await
        .assert_not_found();
    app.get("/admin/resources/companies/1")
        .acting_as(&coordinator)
        .await
        .assert_ok();
    app.get("/admin/resources/locations/4")
        .acting_as(&coordinator)
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn only_super_admins_create_locations(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = user("coordinator@acme.test").await?;
    let admin = user("admin@fleet.test").await?;

    app.get("/admin/resources/locations/new")
        .acting_as(&coordinator)
        .await
        .assert_forbidden();
    app.get("/admin/resources/locations/new")
        .acting_as(&admin)
        .await
        .assert_ok();
    Ok(())
}
