use laravel::testing::prelude::*;
use serde_json::{Value, json};

use app::models::{User, Vehicle};
use app::seeders;

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

async fn detail(app: &Application, user: &User, path: &str) -> Value {
    let response = app
        .get(path)
        .acting_as(user)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;
    let page: Value = serde_json::from_str(&response.text()).expect("the Inertia visit returns a page object");

    page["props"]["record"].clone()
}

#[laravel::test]
async fn vehicle_detail_shows_title_badge_and_color(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let record = detail(&app, &admin, "/admin/resources/vehicles/1").await;

    assert_eq!(record["title"], "2026 Mercedes-Benz S-Class · FLT-0001");
    assert_eq!(record["values"]["status"], "available");
    assert_eq!(record["values"]["color"], "#111111");
    Ok(())
}

#[laravel::test]
async fn driver_rating_is_a_decimal_string(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let record = detail(&app, &admin, "/admin/resources/drivers/1").await;

    assert_eq!(record["values"]["rating"], json!("4.92"));
    Ok(())
}

#[laravel::test]
async fn driver_rating_is_validated(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    for (input, message) in [
        ("4.925", "The rating field may have at most 2 decimal places."),
        ("4,9", "The rating field must be a decimal number."),
        ("5.01", "The rating field must not be greater than 5."),
        ("-0.10", "The rating field must be at least 0."),
    ] {
        app.put("/admin/resources/drivers/1")
            .acting_as(&admin)
            .json(json!({ "rating": input }))
            .await
            .assert_invalid_messages(&[("rating", message)]);
    }
    Ok(())
}

#[laravel::test]
async fn vehicle_color_is_stored_lowercase(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.put("/admin/resources/vehicles/1")
        .acting_as(&admin)
        .json(json!({ "color": "#1E3A8A" }))
        .await
        .assert_redirect_to("/admin/resources/vehicles/1");

    assert_eq!(Vehicle::find_or_fail(1).await?.color, "#1e3a8a");
    Ok(())
}

#[laravel::test]
async fn vehicle_color_must_be_hex(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    for input in ["#FFF", "blue", "#12345g"] {
        app.put("/admin/resources/vehicles/1")
            .acting_as(&admin)
            .json(json!({ "color": input }))
            .await
            .assert_invalid_messages(&[("color", "The color field must be a hex color like #1e3a8a.")]);
    }
    Ok(())
}
