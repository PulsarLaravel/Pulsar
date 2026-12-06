use laravel::http::client::Attachment;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use spatie_medialibrary::{MediaLibrary, ModelRef};

use app::models::User;
use app::seeders;

const LOGO: &[u8] = include_bytes!("../../docs/fleet-media/acme-logo.png");

const REGISTRATION: &[u8] = include_bytes!("../../docs/fleet-media/vehicle-1-registration.pdf");

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

async fn media_items(app: &Application, user: &User, path: &str, attribute: &str) -> Vec<Value> {
    let response = app
        .get(path)
        .acting_as(user)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;
    assert_eq!(response.status(), 200, "{path} is not OK: {}", response.text());
    let page: Value = serde_json::from_str(&response.text()).expect("a page object");

    page["props"]["record"]["values"][attribute]
        .as_array()
        .cloned()
        .unwrap_or_else(|| panic!("{path} {attribute} = {}", page["props"]["record"]["values"][attribute]))
}

async fn stage(app: &Application, user: &User, resource: &str, field: &str, file: Attachment) -> String {
    let response = app
        .post(format!("/admin/uploads/{resource}/{field}"))
        .acting_as(user)
        .attach("file", file)
        .await;
    assert_eq!(response.status(), 200, "upload: {}", response.text());

    response.json()["token"].as_str().expect("a token").to_owned()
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
    })
}

#[laravel::test]
async fn seeded_media_shows_on_detail_pages(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let logo = media_items(&app, &admin, "/admin/resources/companies/1", "logo").await;
    let photos = media_items(&app, &admin, "/admin/resources/vehicles/1", "photos").await;
    let registration = media_items(&app, &admin, "/admin/resources/vehicles/1", "registration").await;

    assert_eq!(logo.len(), 1);
    assert_eq!(logo[0]["name"], "acme-logo.png");
    assert_eq!(logo[0]["mime_type"], "image/png");
    assert_eq!(logo[0]["size"], LOGO.len());
    assert_eq!(photos.len(), 1);
    assert_eq!(photos[0]["thumbnail_url"], "/admin/resources/vehicles/1/media/2/thumb");
    assert_eq!(registration.len(), 1);
    assert_eq!(registration[0]["mime_type"], "application/pdf");
    assert_eq!(registration[0]["thumbnail_url"], Value::Null);
    Ok(())
}

#[laravel::test]
async fn the_panel_serves_originals_and_thumbnails(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let original = app.get("/admin/resources/vehicles/1/media/3").acting_as(&admin).await;
    let thumbnail = app
        .get("/admin/resources/vehicles/1/media/2/thumb")
        .acting_as(&admin)
        .await;

    assert_eq!(original.status(), 200);
    assert_eq!(original.text(), String::from_utf8_lossy(REGISTRATION));
    assert_eq!(thumbnail.status(), 200);
    assert!(
        thumbnail
            .header("content-type")
            .unwrap_or_default()
            .starts_with("image/")
    );
    assert!(!thumbnail.text().is_empty());
    app.get("/admin/resources/vehicles/1/media/3/thumb")
        .acting_as(&admin)
        .await
        .assert_status(404);
    Ok(())
}

#[laravel::test]
async fn uploading_and_saving_vehicle_photos(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let token = stage(
        &app,
        &admin,
        "vehicles",
        "photos",
        Attachment::fake_image("side.png", 32, 20),
    )
    .await;

    app.put("/admin/resources/vehicles/1")
        .acting_as(&admin)
        .json(json!({ "photos": [{ "upload": token }, { "id": 2 }] }))
        .await
        .assert_redirect_to("/admin/resources/vehicles/1");

    let photos = media_items(&app, &admin, "/admin/resources/vehicles/1", "photos").await;
    assert_eq!(photos.len(), 2);
    assert_eq!(photos[0]["name"], "side.png");
    assert_eq!(photos[1]["name"], "vehicle-1-front.jpg");
    let thumbnail = photos[0]["thumbnail_url"].as_str().expect("a thumbnail");
    app.get(thumbnail).acting_as(&admin).await.assert_status(200);
    Ok(())
}

#[laravel::test]
async fn removing_the_registration_deletes_it(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.put("/admin/resources/vehicles/1")
        .acting_as(&admin)
        .json(json!({ "registration": [] }))
        .await
        .assert_redirect_to("/admin/resources/vehicles/1");

    assert!(
        media_items(&app, &admin, "/admin/resources/vehicles/1", "registration")
            .await
            .is_empty()
    );
    app.get("/admin/resources/vehicles/1/media/3")
        .acting_as(&admin)
        .await
        .assert_status(404);
    Ok(())
}

#[laravel::test]
async fn a_registration_must_be_a_pdf_by_its_bytes(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let response = app
        .post("/admin/uploads/vehicles/registration")
        .acting_as(&admin)
        .attach("file", Attachment::from_data(LOGO.to_vec(), "registration.pdf"))
        .await;

    assert_eq!(response.status(), 422);
    assert_eq!(
        response.json()["errors"]["file"],
        "The file field must be a file of type: pdf."
    );
    Ok(())
}

#[laravel::test]
async fn another_users_token_attaches_nothing(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let coordinator = user("coordinator@acme.test").await?;
    let theirs = stage(
        &app,
        &coordinator,
        "vehicles",
        "photos",
        Attachment::fake_image("theirs.png", 8, 8),
    )
    .await;

    app.put("/admin/resources/vehicles/1")
        .acting_as(&admin)
        .json(json!({ "photos": [{ "upload": theirs }] }))
        .await
        .assert_status(422);

    assert_eq!(
        media_items(&app, &admin, "/admin/resources/vehicles/1", "photos")
            .await
            .len(),
        1
    );
    Ok(())
}

#[laravel::test]
async fn a_failed_vehicle_save_attaches_nothing_and_the_token_still_works(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let token = stage(
        &app,
        &admin,
        "vehicles",
        "photos",
        Attachment::fake_image("side.png", 8, 8),
    )
    .await;
    let photos = json!([{ "id": 2 }, { "upload": token }]);

    app.put("/admin/resources/vehicles/1")
        .acting_as(&admin)
        .json(json!({ "mileage": "lots", "photos": photos }))
        .await
        .assert_status(422);
    assert_eq!(
        media_items(&app, &admin, "/admin/resources/vehicles/1", "photos")
            .await
            .len(),
        1
    );

    app.put("/admin/resources/vehicles/1")
        .acting_as(&admin)
        .json(json!({ "photos": photos }))
        .await
        .assert_redirect_to("/admin/resources/vehicles/1");
    assert_eq!(
        media_items(&app, &admin, "/admin/resources/vehicles/1", "photos")
            .await
            .len(),
        2
    );
    Ok(())
}

#[laravel::test]
async fn media_outside_the_scope_is_not_served(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let coordinator = user("coordinator@acme.test").await?;
    let token = stage(
        &app,
        &admin,
        "vehicles",
        "photos",
        Attachment::fake_image("globex.png", 8, 8),
    )
    .await;
    app.put("/admin/resources/vehicles/6")
        .acting_as(&admin)
        .json(json!({ "photos": [{ "upload": token }] }))
        .await
        .assert_redirect_to("/admin/resources/vehicles/6");

    app.get("/admin/resources/vehicles/6/media/4")
        .acting_as(&coordinator)
        .await
        .assert_status(404);
    app.get("/admin/resources/vehicles/2/media/2")
        .acting_as(&admin)
        .await
        .assert_status(404);
    app.get("/admin/resources/vehicles/1/media/2")
        .acting_as(&coordinator)
        .await
        .assert_status(200);
    Ok(())
}

#[laravel::test]
async fn deleting_a_vehicle_drops_its_media(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let mut vehicle = new_vehicle("VOLVO000000000004", "NEW-0005");
    vehicle["photos"] =
        json!([{ "upload": stage(&app, &admin, "vehicles", "photos", Attachment::fake_image("new.png", 8, 8)).await }]);
    app.post("/admin/resources/vehicles")
        .acting_as(&admin)
        .json(vehicle)
        .await
        .assert_redirect_to("/admin/resources/vehicles/13");
    assert_eq!(
        media_items(&app, &admin, "/admin/resources/vehicles/13", "photos")
            .await
            .len(),
        1
    );

    app.delete("/admin/resources/vehicles/13")
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/resources/vehicles");

    let library = laravel::resolve::<MediaLibrary>().await?;
    let remaining = library.get_media(&ModelRef::new("vehicle", 13_i64), "*").await?;
    assert!(
        remaining.is_empty(),
        "deleted vehicle 13 kept {} media",
        remaining.len()
    );
    Ok(())
}

#[laravel::test]
async fn media_is_kept_on_the_private_disk(app: Application) -> laravel::Result<()> {
    storage::fake("local")?;
    app.seed(seeders::fleet).await;

    let library = laravel::resolve::<MediaLibrary>().await?;

    assert_eq!(library.find(1).await?.disk, "local");
    Ok(())
}
