use laravel::testing::prelude::*;
use serde_json::{Value, json};

use app::models::User;
use app::seeders;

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

async fn relation(app: &Application, user: &User, path: &str, name: &str) -> Value {
    let response = app
        .get(path)
        .acting_as(user)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .header("x-inertia-partial-data", format!("relations.{name}"))
        .header("x-inertia-partial-component", "Panel/ResourceDetail")
        .await;
    let page: Value = serde_json::from_str(&response.text()).expect("a page object");

    page["props"]["relations"][name].clone()
}

#[laravel::test]
async fn unavailability_shows_what_it_applies_to(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let record = props(&app, &admin, "/admin/resources/unavailabilities/1").await["record"].clone();

    assert_eq!(
        record["values"]["unavailable"],
        json!({ "type": "vehicle", "id": 4, "title": "2025 BMW 7 Series · FLT-0004", "href": "/admin/resources/vehicles/4" })
    );
    assert_eq!(record["title"], "Maintenance 2026-12-06");
    Ok(())
}

#[laravel::test]
async fn unavailability_of_a_driver(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let record = props(&app, &admin, "/admin/resources/unavailabilities/3").await["record"].clone();

    assert_eq!(
        record["values"]["unavailable"],
        json!({ "type": "driver", "id": 2, "title": "Priya Shah", "href": "/admin/resources/drivers/2" })
    );
    Ok(())
}

#[laravel::test]
async fn vehicle_shows_its_unavailabilities(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let unavailabilities = relation(&app, &admin, "/admin/resources/vehicles/4", "unavailabilities").await;

    let ids: Vec<u64> = unavailabilities["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .filter_map(|row| row["id"].as_u64())
        .collect();
    assert_eq!(ids, [1]);
    assert_eq!(unavailabilities["create_href"], Value::Null);
    let attributes: Vec<&Value> = unavailabilities["fields"]
        .as_array()
        .expect("fields")
        .iter()
        .map(|field| &field["attribute"])
        .collect();
    assert!(!attributes.contains(&&json!("unavailable")));
    Ok(())
}

#[laravel::test]
async fn coordinator_cannot_see_globex_unavailabilities(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = user("coordinator@acme.test").await?;

    app.get("/admin/resources/unavailabilities/4")
        .acting_as(&coordinator)
        .await
        .assert_not_found();
    let index = props(&app, &coordinator, "/admin/resources/unavailabilities").await;
    assert!(index["rows"].as_array().expect("rows").iter().all(|row| row["id"] != 4));
    Ok(())
}

#[laravel::test]
async fn unavailabilities_are_read_only(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.get("/admin/resources/unavailabilities/new")
        .acting_as(&admin)
        .await
        .assert_forbidden();
    app.put("/admin/resources/unavailabilities/1")
        .acting_as(&admin)
        .json(json!({ "notes": "x" }))
        .await
        .assert_forbidden();
    app.delete("/admin/resources/unavailabilities/1")
        .acting_as(&admin)
        .await
        .assert_forbidden();
    Ok(())
}
