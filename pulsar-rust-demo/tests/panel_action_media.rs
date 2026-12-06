use laravel::http::client::Attachment;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use spatie_medialibrary::{MediaLibrary, ModelRef};

use app::models::User;
use app::seeders;

const CHECK_IN_UPLOADS: &str = "/admin/uploads/reservations/actions/check-in/damage_photos";
const CHECK_IN: &str = "/admin/resources/reservations/actions/check-in";
const FRONT: &[u8] = include_bytes!("../../docs/fleet-media/vehicle-1-front.jpg");
const REGISTRATION: &[u8] = include_bytes!("../../docs/fleet-media/vehicle-1-registration.pdf");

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

async fn stage(app: &Application, user: &User, name: &str) -> String {
    let response = app
        .post(CHECK_IN_UPLOADS)
        .acting_as(user)
        .attach("file", Attachment::fake_image(name, 8, 8))
        .await;
    assert_eq!(response.status(), 200, "upload: {}", response.text());

    response.json()["token"].as_str().expect("a token").to_owned()
}

async fn damage_photos(app: &Application, user: &User, id: u64) -> Vec<String> {
    let page = page_at(app, user, &format!("/admin/resources/reservations/{id}")).await;

    page["props"]["record"]["values"]["damage_photos"]
        .as_array()
        .expect("a media list")
        .iter()
        .map(|item| item["name"].as_str().unwrap_or_default().to_owned())
        .collect()
}

fn check_in(odometer: i64, photos: Value) -> Value {
    json!({ "ids": [9], "odometer": odometer, "fuel": 80, "damage_photos": photos })
}

#[laravel::test]
async fn checking_in_with_damage_photos_attaches_them(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let token = stage(&app, &admin, "scratch.png").await;

    let response = app
        .post(CHECK_IN)
        .acting_as(&admin)
        .from("/admin/resources/reservations/9")
        .json(check_in(21500, json!([{ "upload": token }])))
        .await;

    assert_eq!(response.status(), 302, "{}", response.text());
    assert_eq!(damage_photos(&app, &admin, 9).await, ["scratch.png"]);
    Ok(())
}

#[laravel::test]
async fn check_in_appends_to_existing_damage_photos(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let library = laravel::resolve::<MediaLibrary>().await?;
    library
        .add_media_from_bytes(&ModelRef::new("reservation", 9_i64), "before.jpg", FRONT.to_vec())
        .to_media_collection("damage_photos", None)
        .await?;
    let token = stage(&app, &admin, "after.png").await;

    app.post(CHECK_IN)
        .acting_as(&admin)
        .json(check_in(21500, json!([{ "upload": token }])))
        .await;

    assert_eq!(damage_photos(&app, &admin, 9).await, ["before.jpg", "after.png"]);
    Ok(())
}

#[laravel::test]
async fn a_failed_check_in_attaches_nothing_and_the_token_still_works(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let token = stage(&app, &admin, "dent.png").await;
    let photos = json!([{ "upload": token }]);

    let failed = app
        .post(CHECK_IN)
        .acting_as(&admin)
        .json(check_in(100, photos.clone()))
        .await;
    assert_eq!(failed.status(), 422, "{}", failed.text());
    assert!(damage_photos(&app, &admin, 9).await.is_empty());

    app.post(CHECK_IN).acting_as(&admin).json(check_in(21500, photos)).await;
    assert_eq!(damage_photos(&app, &admin, 9).await.len(), 1);
    Ok(())
}

#[laravel::test]
async fn action_media_accepts_only_uploads(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let response = app
        .post(CHECK_IN)
        .acting_as(&admin)
        .json(check_in(21500, json!([{ "id": 1 }])))
        .await;

    assert_eq!(response.status(), 422);
    assert_eq!(
        response.json()["errors"]["damage_photos"],
        json!(["The selected damage photos is invalid."])
    );
    Ok(())
}

#[laravel::test]
async fn action_uploads_follow_the_action_gate_and_the_field(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let viewer = user("robert@acme.test").await?;
    let admin = user("admin@fleet.test").await?;
    let forbidden = [
        (&viewer, CHECK_IN_UPLOADS),
        (&admin, "/admin/uploads/reservations/actions/check-in/notes"),
        (&admin, "/admin/uploads/reservations/actions/check-out/damage_photos"),
    ];

    for (who, path) in forbidden {
        let response = app
            .post(path)
            .acting_as(who)
            .attach("file", Attachment::fake_image("x.png", 8, 8))
            .await;
        assert_eq!(response.status(), 403, "{path}");
    }
    let disguised = app
        .post(CHECK_IN_UPLOADS)
        .acting_as(&admin)
        .attach("file", Attachment::from_data(REGISTRATION.to_vec(), "photo.png"))
        .await;
    assert_eq!(disguised.status(), 422);
    assert!(
        disguised
            .text()
            .contains("The file field must be a file of type: jpg, png."),
        "{}",
        disguised.text()
    );
    Ok(())
}

#[laravel::test]
async fn the_check_in_descriptor_carries_its_upload_url(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let page = page_at(&app, &admin, "/admin/resources/reservations/9").await;

    let check_in = page["props"]["actions"]
        .as_array()
        .expect("actions")
        .iter()
        .find(|action| action["key"] == "check-in")
        .cloned()
        .expect("check-in");
    let photos = check_in["fields"]
        .as_array()
        .expect("fields")
        .last()
        .cloned()
        .expect("a field");
    assert_eq!(photos["attribute"], json!("damage_photos"));
    assert_eq!(photos["component"], json!("images"));
    assert_eq!(photos["upload_url"], json!(CHECK_IN_UPLOADS));
    Ok(())
}

#[laravel::test]
async fn preferences_save_and_render(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.put("/admin/resources/users/3")
        .acting_as(&admin)
        .json(json!({ "preferences": "**Window seat**" }))
        .await
        .assert_redirect();
    let page = page_at(&app, &admin, "/admin/resources/users/3").await;

    let preferences = page["props"]["record"]["values"]["preferences"]
        .as_str()
        .unwrap_or_default();
    assert!(preferences.contains("<strong>Window seat</strong>"), "{preferences}");
    Ok(())
}
