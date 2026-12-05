use laravel::testing::prelude::*;
use serde_json::{Value, json};

use app::models::User;
use app::seeders;

fn mcp_app() -> Application {
    app::testing::configure_with(app::panel().mcp()).create()
}

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

#[laravel::test]
async fn a_location_refuses_an_unknown_timezone(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let response = app
        .put("/admin/resources/locations/1")
        .acting_as(&admin)
        .json(json!({ "timezone": "Mars/Base" }))
        .await;

    assert_eq!(response.status(), 422);
    assert_eq!(
        response.json()["errors"]["timezone"],
        json!(["The timezone field must be a valid timezone."])
    );
    Ok(())
}

#[laravel::test]
async fn a_location_accepts_a_known_timezone(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    for body in [
        json!({ "timezone": "Europe/London" }),
        json!({ "phone": "+44 20 5550 0100" }),
    ] {
        app.put("/admin/resources/locations/1")
            .acting_as(&admin)
            .json(body)
            .await
            .assert_redirect();
    }
    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn tools_run_field_rules(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let owner = user("admin@fleet.test").await?;
    let token = panel::issue_token(&owner.id.to_string(), Some("0"), "Test").await?;

    let response = app
        .post("/admin/mcp")
        .header("authorization", format!("Bearer {token}"))
        .json(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": "locations_update", "arguments": { "id": 1, "timezone": "Mars/Base" } },
        }))
        .await;
    let answer: Value = serde_json::from_str(&response.text()).expect("a JSON-RPC answer");

    assert_eq!(answer["result"]["isError"], json!(true));
    assert!(
        answer["result"]
            .to_string()
            .contains("The timezone field must be a valid timezone."),
        "{answer}"
    );
    Ok(())
}
