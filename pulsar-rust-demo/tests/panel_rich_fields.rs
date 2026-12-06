use laravel::testing::prelude::*;
use serde_json::{Value, json};

use app::models::User;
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
    assert_eq!(response.status(), 200, "{path} is not OK: {}", response.text());

    serde_json::from_str(&response.text()).expect("a page object")
}

fn values_of(page: &Value) -> Value {
    if page["props"]["record"].is_object() {
        return page["props"]["record"]["values"].clone();
    }

    page["props"]["values"].clone()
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

fn sorted_row_ids(page: &Value) -> Vec<u64> {
    let mut ids: Vec<u64> = page["props"]["rows"]
        .as_array()
        .expect("rows are a list")
        .iter()
        .filter_map(|row| row["id"].as_u64())
        .collect();
    ids.sort_unstable();

    ids
}

async fn values_at(app: &Application, user: &User, path: &str) -> Value {
    values_of(&page_at(app, user, path).await)
}

#[laravel::test]
async fn vehicle_detail_shows_seeded_features_and_rendered_notes(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let page = page_at(&app, &admin, "/admin/resources/vehicles/1").await;
    let values = values_of(&page);

    assert_eq!(values["features"], json!(["Wi-Fi", "Privacy glass"]));
    let notes = values["notes"].as_str().unwrap_or_default();
    assert!(
        notes.contains(r#"<h2 id="service-history">Service history</h2>"#),
        "{notes}"
    );
    assert!(notes.contains("<em>replaced</em>"), "{notes}");
    assert_eq!(descriptor(&page, "notes")["rendered"], true);
    Ok(())
}

#[laravel::test]
async fn vehicle_form_keeps_the_notes_source_and_suggests_features(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let page = page_at(&app, &admin, "/admin/resources/vehicles/1/edit").await;

    assert!(
        values_of(&page)["notes"]
            .as_str()
            .unwrap_or_default()
            .starts_with("## Service history")
    );
    let mut suggested: Vec<String> = descriptor(&page, "features")["options"]
        .as_array()
        .expect("options are a list")
        .iter()
        .map(|option| option["value"].as_str().unwrap_or_default().to_owned())
        .collect();
    suggested.sort();
    assert_eq!(suggested, ["Child seat", "Massage seats", "Privacy glass", "Wi-Fi"]);
    Ok(())
}

#[laravel::test]
async fn saving_features_syncs_the_vehicles_tags(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.put("/admin/resources/vehicles/1")
        .acting_as(&admin)
        .json(json!({ "features": ["Wi-Fi", "Cooler"] }))
        .await
        .assert_redirect_to("/admin/resources/vehicles/1");

    assert_eq!(
        values_at(&app, &admin, "/admin/resources/vehicles/1").await["features"],
        json!(["Wi-Fi", "Cooler"])
    );
    assert_eq!(
        values_at(&app, &admin, "/admin/resources/vehicles/2").await["features"],
        json!(["Wi-Fi", "Child seat"])
    );
    Ok(())
}

#[laravel::test]
async fn a_failed_vehicle_update_keeps_its_features(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.put("/admin/resources/vehicles/1")
        .acting_as(&admin)
        .json(json!({ "mileage": "lots", "features": ["Cooler"] }))
        .await
        .assert_status(422);

    assert_eq!(
        values_at(&app, &admin, "/admin/resources/vehicles/1").await["features"],
        json!(["Wi-Fi", "Privacy glass"])
    );
    Ok(())
}

#[laravel::test]
async fn filtering_vehicles_by_feature_keeps_the_scope(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let coordinator = user("coordinator@acme.test").await?;
    let wifi = spatie_tags::Tags::new("en")?
        .find("Wi-Fi", Some("features"))
        .await?
        .expect("Wi-Fi is seeded");
    let path = format!("/admin/resources/vehicles?filter_feature={}", wifi.id);

    let everything = page_at(&app, &admin, &path).await;
    let acme = page_at(&app, &coordinator, &path).await;

    assert_eq!(sorted_row_ids(&everything), [1, 2, 6]);
    assert_eq!(sorted_row_ids(&acme), [1, 2]);
    Ok(())
}

#[laravel::test]
async fn driver_detail_shows_languages(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    assert_eq!(
        values_at(&app, &admin, "/admin/resources/drivers/1").await["languages"],
        json!(["English", "Spanish"])
    );
    Ok(())
}

#[laravel::test]
async fn notes_never_render_a_script(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.put("/admin/resources/vehicles/1")
        .acting_as(&admin)
        .json(json!({ "notes": "<script>alert(1)</script>\n\n[x](javascript:alert(1))" }))
        .await
        .assert_redirect_to("/admin/resources/vehicles/1");

    let notes = values_at(&app, &admin, "/admin/resources/vehicles/1").await["notes"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(!notes.contains("<script") && !notes.contains("javascript:"), "{notes}");
    Ok(())
}

fn new_vehicle(vin: &str, plate: &str) -> Value {
    json!({
        "year": 2024,
        "make": "Volvo",
        "model": "XC90",
        "vin": vin,
        "license_plate": plate,
        "location_id": 1,
        "color": "#1e3a8a",
        "mileage": 120,
        "fuel_type": "hybrid",
        "seats": 7,
        "features": ["Cooler"],
    })
}

#[laravel::test]
async fn creating_a_vehicle_saves_its_features(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.post("/admin/resources/vehicles")
        .acting_as(&admin)
        .json(new_vehicle("VOLVO000000000004", "NEW-0005"))
        .await
        .assert_redirect_to("/admin/resources/vehicles/13");

    assert_eq!(
        values_at(&app, &admin, "/admin/resources/vehicles/13").await["features"],
        json!(["Cooler"])
    );
    Ok(())
}

#[laravel::test]
async fn deleting_a_vehicle_drops_its_features(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    app.post("/admin/resources/vehicles")
        .acting_as(&admin)
        .json(new_vehicle("VOLVO000000000004", "NEW-0005"))
        .await
        .assert_redirect_to("/admin/resources/vehicles/13");

    app.delete("/admin/resources/vehicles/13")
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/resources/vehicles");

    let left = spatie_tags::Taggable::new("vehicle", 13).tags().get().await?;
    assert!(left.is_empty(), "deleted vehicle 13 still has {} tags", left.len());
    Ok(())
}

#[laravel::test]
async fn too_many_tags_save_nothing(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let names: Vec<String> = (0..21).map(|number| format!("feature {number}")).collect();

    app.put("/admin/resources/vehicles/1")
        .acting_as(&admin)
        .json(json!({ "mileage": 9001, "features": names }))
        .await
        .assert_status(422);

    let values = values_at(&app, &admin, "/admin/resources/vehicles/1").await;
    assert_eq!(values["features"], json!(["Wi-Fi", "Privacy glass"]));
    assert_ne!(values["mileage"], 9001);
    Ok(())
}
