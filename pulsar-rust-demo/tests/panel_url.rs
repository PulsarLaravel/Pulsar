use std::collections::HashMap;

use laravel::db::Json;
use laravel::model::update;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use app::admin::VehiclesResource;
use app::models::{Location, OpeningHours, Reservation, User, Vehicle};
use app::seeders;
use panel::Resource;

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
    assert_eq!(response.status(), 200, "{path} is not OK: {}", response.text());

    serde_json::from_str(&response.text()).expect("a page object")
}

fn descriptor(page: &Value, attribute: &str) -> Value {
    page["props"]["fields"]
        .as_array()
        .expect("fields are a list")
        .iter()
        .find(|field| field["attribute"] == attribute)
        .cloned()
        .unwrap_or(Value::Null)
}

fn query_of(address: &str) -> HashMap<String, String> {
    url::Url::parse(address)
        .expect("an absolute address")
        .query_pairs()
        .into_owned()
        .collect()
}

#[laravel::test]
async fn the_website_is_a_url_field(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.put("/admin/resources/companies/1")
        .acting_as(&admin)
        .json(json!({ "website": "https://acme.example" }))
        .await
        .assert_redirect();
    let page = page_at(&app, &admin, "/admin/resources/companies/1").await;

    assert_eq!(
        page["props"]["record"]["values"]["website"],
        json!("https://acme.example")
    );
    let website = descriptor(&page, "website");
    assert_eq!(website["component"], json!("url"));
    assert_eq!(website["link_text"], Value::Null);
    assert!(website.as_object().expect("a descriptor").contains_key("link_text"));
    for bad in ["ftp://acme.example", "acme.example", "javascript:alert(1)", "https://"] {
        let response = app
            .put("/admin/resources/companies/1")
            .acting_as(&admin)
            .json(json!({ "website": bad }))
            .await;
        assert_eq!(response.status(), 422, "{bad}");
        assert!(
            response.text().contains("The website field must be a valid URL."),
            "{bad}: {}",
            response.text()
        );
    }
    Ok(())
}

fn app_with_mcp() -> Application {
    app::testing::configure_with(app::panel().mcp()).create()
}

#[laravel::test(app = app_with_mcp)]
async fn url_fields_in_tool_schemas(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let owner = user("admin@fleet.test").await?;
    let token = panel::issue_token(&owner.id.to_string(), Some("0"), "Test").await?;

    let response = app
        .post("/admin/mcp")
        .header("authorization", format!("Bearer {token}"))
        .json(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {} }))
        .await;
    let listed: Value = serde_json::from_str(&response.text()).expect("a JSON-RPC answer");
    let update = listed["result"]["tools"]
        .as_array()
        .expect("a tool list")
        .iter()
        .find(|tool| tool["name"] == "companies_update")
        .cloned()
        .expect("companies_update");

    assert_eq!(
        update["inputSchema"]["properties"]["website"],
        json!({ "description": "Website", "type": "string", "format": "uri", "maxLength": 200 })
    );
    Ok(())
}

#[laravel::test]
async fn a_location_shows_its_opening_hours(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let hours: OpeningHours = serde_json::from_value(json!({
        "monday": ["08:00-20:00"],
        "tuesday": ["08:00-20:00"],
        "wednesday": ["08:00-20:00"],
        "thursday": ["08:00-20:00"],
        "friday": ["08:00-20:00"],
        "saturday": ["09:00-12:00", "13:00-17:00"],
        "sunday": [],
    }))?;
    let mut location = Location::find_or_fail(2).await?;
    update!(location {
        opening_hours: Json(hours)
    })
    .await?;

    let always = page_at(&app, &admin, "/admin/resources/locations/1").await;
    let split = page_at(&app, &admin, "/admin/resources/locations/2").await;

    assert_eq!(
        always["props"]["record"]["values"]["opening_hours"],
        json!("Mon–Sun 06:00-23:00")
    );
    assert_eq!(
        split["props"]["record"]["values"]["opening_hours"],
        json!("Mon–Fri 08:00-20:00; Sat 09:00-12:00, 13:00-17:00; Sun closed")
    );
    Ok(())
}

#[laravel::test]
async fn a_reservation_offers_calendar_links(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let reservation = Reservation::find_or_fail(1).await?;
    let vehicle = Vehicle::find_or_fail(reservation.vehicle_id).await?;
    let location = Location::find_or_fail(vehicle.location_id).await?;

    let page = page_at(&app, &admin, "/admin/resources/reservations/1").await;

    let values = &page["props"]["record"]["values"];
    let google = values["google_calendar"].as_str().unwrap_or_default();
    let outlook = values["outlook"].as_str().unwrap_or_default();
    assert!(
        google.starts_with("https://calendar.google.com/calendar/render?"),
        "{google}"
    );
    let query = query_of(google);
    let start = reservation
        .starts_at
        .in_tz(&location.timezone)?
        .strftime("%Y%m%dT%H%M%S")
        .to_string();
    let end = reservation
        .ends_at
        .in_tz(&location.timezone)?
        .strftime("%Y%m%dT%H%M%S")
        .to_string();
    assert_eq!(query["dates"], format!("{start}/{end}"));
    assert_eq!(query["ctz"], location.timezone);
    assert_eq!(
        query["text"],
        format!("Reservation: {}", VehiclesResource::title(&vehicle))
    );
    assert_eq!(
        query["location"],
        format!("{}, {}, {}", location.name, location.address, location.city)
    );
    assert!(outlook.starts_with("https://outlook.live.com/calendar/"), "{outlook}");
    assert_eq!(
        descriptor(&page, "google_calendar")["link_text"],
        json!("Add to Google Calendar")
    );
    assert_eq!(descriptor(&page, "outlook")["link_text"], json!("Add to Outlook"));
    Ok(())
}

#[laravel::test]
async fn a_mistyped_timezone_keeps_the_detail_pages_working(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let reservation = Reservation::find_or_fail(1).await?;
    let vehicle = Vehicle::find_or_fail(reservation.vehicle_id).await?;
    let mut location = Location::find_or_fail(vehicle.location_id).await?;
    update!(location { timezone: "Mars/Base" }).await?;

    let shown = page_at(
        &app,
        &admin,
        &format!("/admin/resources/locations/{}", vehicle.location_id),
    )
    .await;
    let page = page_at(&app, &admin, "/admin/resources/reservations/1").await;

    assert_eq!(
        shown["props"]["record"]["values"]["opening_hours"],
        json!("Mon–Sun 06:00-23:00")
    );
    assert_eq!(page["props"]["record"]["values"]["google_calendar"], Value::Null);
    assert_eq!(page["props"]["record"]["values"]["outlook"], Value::Null);
    Ok(())
}
