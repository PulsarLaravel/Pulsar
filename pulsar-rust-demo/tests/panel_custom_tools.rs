use laravel::testing::prelude::*;
use serde_json::{Value, json};

use app::models::User;
use app::seeders;

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

async fn token_for(email: &str, team: &str) -> laravel::Result<String> {
    let owner = user(email).await?;
    panel::issue_token(&owner.id.to_string(), Some(team), "Test").await
}

async fn rpc(app: &Application, token: &str, method: &str, params: Value) -> Value {
    let response = app
        .post("/admin/mcp")
        .header("authorization", format!("Bearer {token}"))
        .json(json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }))
        .await;
    assert_eq!(response.status(), 200, "{method}: {}", response.text());

    response.json()
}

async fn listed(app: &Application, token: &str) -> Vec<Value> {
    rpc(app, token, "tools/list", json!({})).await["result"]["tools"]
        .as_array()
        .cloned()
        .expect("tools")
}

async fn call(app: &Application, token: &str, arguments: Value) -> Value {
    rpc(
        app,
        token,
        "tools/call",
        json!({ "name": "find_available_vehicles", "arguments": arguments }),
    )
    .await["result"]
        .clone()
}

async fn index_total(app: &Application, user: &User, path: &str) -> u64 {
    let response = app
        .get(path)
        .acting_as(user)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;
    let page: Value = serde_json::from_str(&response.text()).expect("a page object");

    page["props"]["pagination"]["total"].as_u64().expect("a total")
}

#[laravel::test]
async fn custom_tool_is_listed_with_its_schema(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let token = token_for("admin@fleet.test", "0").await?;

    let tool = listed(&app, &token)
        .await
        .into_iter()
        .find(|tool| tool["name"] == "find_available_vehicles")
        .expect("find_available_vehicles is listed");

    assert_eq!(
        tool["inputSchema"],
        json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["from", "to"],
            "properties": {
                "from": { "type": "string", "format": "date", "description": "The first day the vehicle is needed." },
                "to": { "type": "string", "format": "date", "description": "The last day the vehicle is needed." },
                "location_id": { "type": "integer", "description": "Only vehicles at this location." },
            },
        })
    );
    assert_eq!(tool["title"], "Find available vehicles");
    assert_eq!(
        tool["annotations"],
        json!({ "readOnlyHint": true, "destructiveHint": false })
    );
    Ok(())
}

#[laravel::test]
async fn custom_tool_finds_available_vehicles_in_scope(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = user("coordinator@acme.test").await?;
    let token = token_for("coordinator@acme.test", "1").await?;

    let anywhere = call(&app, &token, json!({ "from": "2026-12-07", "to": "2026-12-08" })).await;
    let garage = call(
        &app,
        &token,
        json!({ "from": "2026-12-07", "to": "2026-12-08", "location_id": 1 }),
    )
    .await;

    let query = "/admin/resources/vehicles?filter_available_from=2026-12-07&filter_available_to=2026-12-08";
    let block = &anywhere["structuredContent"]["blocks"][0];
    assert_eq!(anywhere["isError"], false);
    assert_eq!(block["type"], "records");
    assert_eq!(
        block["total"].as_u64(),
        Some(index_total(&app, &coordinator, query).await)
    );
    assert_eq!(
        garage["structuredContent"]["blocks"][0]["total"].as_u64(),
        Some(index_total(&app, &coordinator, &format!("{query}&filter_location_id=1")).await)
    );
    Ok(())
}

#[laravel::test]
async fn custom_tool_arguments_are_checked(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let token = token_for("admin@fleet.test", "0").await?;

    let missing = call(&app, &token, json!({ "from": "2026-12-07" })).await;
    let wrong = call(
        &app,
        &token,
        json!({ "from": "soon", "to": "2026-12-08", "location_id": "one" }),
    )
    .await;

    assert_eq!(missing["isError"], true);
    assert_eq!(
        missing["structuredContent"]["blocks"][0],
        json!({ "type": "error", "message": "The given data was invalid.", "errors": { "to": ["The to field is required."] } })
    );
    assert_eq!(
        wrong["structuredContent"]["blocks"][0]["errors"],
        json!({ "from": ["The from field is invalid."], "location_id": ["The location_id field is invalid."] })
    );
    Ok(())
}

#[laravel::test]
async fn custom_tools_need_their_permission(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let viewer = token_for("robert@acme.test", "1").await?;
    let manager = token_for("coordinator@acme.test", "1").await?;

    let refused = call(&app, &viewer, json!({ "from": "2026-12-07", "to": "2026-12-08" })).await;

    assert_eq!(
        refused["structuredContent"]["blocks"][0]["message"],
        "This action is unauthorized."
    );
    assert!(
        !listed(&app, &viewer)
            .await
            .iter()
            .any(|tool| tool["name"] == "find_available_vehicles")
    );
    assert!(
        listed(&app, &manager)
            .await
            .iter()
            .any(|tool| tool["name"] == "find_available_vehicles")
    );
    Ok(())
}

#[test]
fn tool_names_must_be_valid_and_unique() {
    assert_eq!(
        panel::validate_tool_names(&["vehicles_search"], &["Find Vehicles"]),
        Err("panel: tool name \"Find Vehicles\" must match ^[a-z][a-z0-9_]{0,63}$".to_owned())
    );
    assert_eq!(
        panel::validate_tool_names(&["vehicles_search"], &["find_vehicles", "find_vehicles"]),
        Err("panel: two tools use the name \"find_vehicles\"".to_owned())
    );
    assert_eq!(
        panel::validate_tool_names(&["vehicles_search"], &["vehicles_search"]),
        Err("panel: two tools use the name \"vehicles_search\"".to_owned())
    );
    assert_eq!(
        panel::validate_tool_names(&["vehicles_search"], &["find_vehicles"]),
        Ok(())
    );
}
