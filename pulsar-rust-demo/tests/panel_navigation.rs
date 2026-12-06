use laravel::testing::prelude::*;
use serde_json::{Value, json};

use app::models::User;
use app::seeders;

#[laravel::test]
async fn navigation_lists_dashboards_then_grouped_resources(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = User::query()
        .filter(User::email.eq("admin@fleet.test"))
        .first_or_fail()
        .await?;

    let response = app
        .get("/admin")
        .acting_as(&admin)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;
    let page: Value = serde_json::from_str(&response.text()).expect("a page object");

    let got: Vec<Value> = page["props"]["navigation"]
        .as_array()
        .expect("navigation")
        .iter()
        .map(|item| json!({ "key": item["key"], "section": item["section"], "group": item["group"], "icon": item["icon"], "href": item["href"] }))
        .collect();
    let resource = |key: &str, group: &str, icon: &str| json!({ "key": key, "section": "resources", "group": group, "icon": icon, "href": format!("/admin/resources/{key}") });
    let admin_item = |key: &str, icon: &str| {
        json!({ "key": key, "section": "admin", "group": null, "icon": icon, "href": format!("/admin/resources/{key}") })
    };
    assert_eq!(
        got,
        [
            json!({ "key": "dashboard-fleet", "section": "dashboards", "group": null, "icon": "layout-dashboard", "href": "/admin" }),
            resource("cars", "Fleet", "car"),
            resource("companies", "Customers", "building-2"),
            resource("drivers", "Fleet", "user-round"),
            resource("locations", "Fleet", "map-pin"),
            resource("reservations", "Fleet", "calendar-check"),
            resource("unavailabilities", "Fleet", "calendar-x"),
            resource("users", "Customers", "users"),
            admin_item("activity", "history"),
            admin_item("roles", "shield"),
            admin_item("permissions", "key-round"),
        ]
    );
    Ok(())
}
