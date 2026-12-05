use laravel::testing::prelude::*;
use serde_json::{Value, json};

use app::models::{Driver, User};
use app::seeders;

const ACME_DRIVER: u64 = 1;
const GLOBEX_DRIVER: u64 = 4;
const ACME_LOCATION: u64 = 1;
const GLOBEX_LOCATION: u64 = 4;

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

fn new_driver(license: &str, location: u64) -> Value {
    json!({
        "name": "Ada Lovelace",
        "location_id": location,
        "phone": "+1 312 555 0199",
        "email": "ada@drivers.test",
        "license_number": license,
        "license_expiry": "2029-01-31",
    })
}

#[laravel::test]
async fn driver_detail_shows_the_license_expiry_as_a_date(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let response = app
        .get(format!("/admin/resources/drivers/{ACME_DRIVER}"))
        .acting_as(&admin)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;
    let page: Value = serde_json::from_str(&response.text()).expect("the Inertia visit returns a page object");
    let values = &page["props"]["record"]["values"];

    assert_eq!(values["name"], "Marcus Bell");
    assert_eq!(values["license_expiry"], "2028-04-30");
    Ok(())
}

#[laravel::test]
async fn store_creates_a_driver_with_its_license_expiry(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.post("/admin/resources/drivers")
        .acting_as(&admin)
        .json(new_driver("IL-D400-9001", ACME_LOCATION))
        .await
        .assert_redirect_to("/admin/resources/drivers/7");

    assert_eq!(Driver::find_or_fail(7).await?.license_expiry.to_string(), "2029-01-31");
    Ok(())
}

#[laravel::test]
async fn edit_changes_the_license_expiry(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.put(format!("/admin/resources/drivers/{ACME_DRIVER}"))
        .acting_as(&admin)
        .json(json!({ "license_expiry": "2031-12-01" }))
        .await
        .assert_redirect_to("/admin/resources/drivers/1");

    assert_eq!(
        Driver::find_or_fail(ACME_DRIVER).await?.license_expiry.to_string(),
        "2031-12-01"
    );
    Ok(())
}

#[laravel::test]
async fn store_refuses_a_license_expiry_that_is_not_a_date(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let mut attempt = new_driver("IL-D400-9002", ACME_LOCATION);
    attempt["license_expiry"] = json!("next tuesday");

    app.post("/admin/resources/drivers")
        .acting_as(&admin)
        .json(attempt)
        .await
        .assert_invalid_messages(&[("license_expiry", "The license expiry field must be a date.")]);
    Ok(())
}

#[laravel::test]
async fn store_refuses_a_duplicate_license_number(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.post("/admin/resources/drivers")
        .acting_as(&admin)
        .json(new_driver("IL-D400-1001", ACME_LOCATION))
        .await
        .assert_invalid_messages(&[("license_number", "That license is already on file for another driver.")]);
    Ok(())
}

#[laravel::test]
async fn driver_with_reservations_cannot_be_deleted(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let response = app
        .delete(format!("/admin/resources/drivers/{ACME_DRIVER}"))
        .acting_as(&admin)
        .header("accept", "application/json")
        .await;
    response.assert_status(403);
    assert_eq!(
        response.json()["message"],
        "This driver has reservations and can't be deleted."
    );
    assert!(Driver::find(ACME_DRIVER).await?.is_some());
    Ok(())
}

#[laravel::test]
async fn driver_without_reservations_can_be_deleted(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    app.post("/admin/resources/drivers")
        .acting_as(&admin)
        .json(new_driver("IL-D400-9003", ACME_LOCATION))
        .await
        .assert_redirect_to("/admin/resources/drivers/7");

    app.delete("/admin/resources/drivers/7")
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/resources/drivers");

    assert!(Driver::find(7).await?.is_none());
    Ok(())
}

#[laravel::test]
async fn coordinator_cannot_see_another_companys_driver(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = user("coordinator@acme.test").await?;

    app.get(format!("/admin/resources/drivers/{GLOBEX_DRIVER}"))
        .acting_as(&coordinator)
        .await
        .assert_not_found();
    app.get(format!("/admin/resources/drivers/{ACME_DRIVER}"))
        .acting_as(&coordinator)
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn store_refuses_a_driver_at_another_companys_location(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = user("coordinator@acme.test").await?;

    app.post("/admin/resources/drivers")
        .acting_as(&coordinator)
        .json(new_driver("IL-D400-9004", GLOBEX_LOCATION))
        .await
        .assert_invalid_messages(&[("location_id", "The selected location is invalid.")]);
    Ok(())
}
