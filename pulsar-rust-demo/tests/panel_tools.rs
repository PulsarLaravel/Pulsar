use laravel::testing::prelude::*;
use serde_json::{Map, Value, json};
use spatie_activitylog::Activity;

use app::models::{Driver, User, Vehicle};
use app::seeders;

fn app_with_mcp() -> Application {
    app::testing::configure_with(app::panel().mcp()).create()
}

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

async fn tools(app: &Application, token: &str) -> Vec<Value> {
    rpc(app, token, "tools/list", json!({})).await["result"]["tools"]
        .as_array()
        .cloned()
        .expect("a tool list")
}

async fn names(app: &Application, token: &str) -> Vec<String> {
    tools(app, token)
        .await
        .iter()
        .map(|tool| tool["name"].as_str().unwrap_or_default().to_owned())
        .collect()
}

async fn tool(app: &Application, token: &str, name: &str) -> Value {
    tools(app, token)
        .await
        .into_iter()
        .find(|tool| tool["name"] == name)
        .unwrap_or_else(|| panic!("{name} isn't listed"))
}

struct Outcome {
    blocks: Vec<Value>,
    failed: bool,
}

async fn call(app: &Application, token: &str, name: &str, arguments: Value) -> Outcome {
    let answer = rpc(
        app,
        token,
        "tools/call",
        json!({ "name": name, "arguments": arguments }),
    )
    .await;
    let result = &answer["result"];
    assert!(result.is_object(), "{name} answered {answer}");
    let blocks = result["structuredContent"]["blocks"]
        .as_array()
        .cloned()
        .expect("blocks");
    let text: Value =
        serde_json::from_str(result["content"][0]["text"].as_str().unwrap_or_default()).expect("JSON text");
    assert_eq!(text, Value::Array(blocks.clone()), "the text content holds the blocks");

    Outcome {
        blocks,
        failed: result["isError"] == true,
    }
}

fn succeeded(outcome: Outcome) -> Vec<Value> {
    assert!(!outcome.failed, "the tool failed: {:?}", outcome.blocks);

    outcome.blocks
}

fn failure(outcome: Outcome) -> (String, Map<String, Value>) {
    assert!(
        outcome.failed && outcome.blocks.len() == 1 && outcome.blocks[0]["type"] == "error",
        "{:?}",
        outcome.blocks
    );

    (
        outcome.blocks[0]["message"].as_str().unwrap_or_default().to_owned(),
        outcome.blocks[0]["errors"].as_object().cloned().unwrap_or_default(),
    )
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

async fn index_total(app: &Application, user: &User, path: &str) -> u64 {
    page_at(app, user, path).await["props"]["pagination"]["total"]
        .as_u64()
        .expect("a total")
}

async fn outside_vehicle(app: &Application) -> laravel::Result<u64> {
    let admin = user("admin@fleet.test").await?;
    let coordinator = user("coordinator@acme.test").await?;
    let theirs = page_at(app, &coordinator, "/admin/resources/vehicles").await["props"]["rows"].clone();
    let everyone = page_at(app, &admin, "/admin/resources/vehicles").await["props"]["rows"].clone();

    Ok(everyone
        .as_array()
        .expect("rows")
        .iter()
        .map(|row| row["id"].as_u64().expect("an id"))
        .find(|id| {
            !theirs
                .as_array()
                .expect("rows")
                .iter()
                .any(|row| row["id"] == json!(id))
        })
        .expect("a vehicle outside the coordinator's scope"))
}

async fn find_vehicle(id: u64) -> laravel::Result<Vehicle> {
    Vehicle::query().filter(Vehicle::id.eq(id)).first_or_fail().await
}

#[laravel::test(app = app_with_mcp)]
async fn tools_list_follows_the_policies(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = token_for("admin@fleet.test", "0").await?;
    let viewer = token_for("robert@acme.test", "1").await?;

    let everything = names(&app, &admin).await;
    let limited = names(&app, &viewer).await;

    for name in [
        "vehicles_search",
        "vehicles_get",
        "vehicles_create",
        "vehicles_update",
        "vehicles_delete",
        "vehicles_take_out_of_rotation",
        "drivers_create",
        "reservations_search",
    ] {
        assert!(
            everything.iter().any(|each| each == name),
            "admin tools {everything:?} lack {name}"
        );
    }
    assert!(limited.iter().any(|each| each == "vehicles_search"));
    assert!(
        !limited
            .iter()
            .any(|each| each == "vehicles_create" || each == "vehicles_take_out_of_rotation"),
        "viewer tools = {limited:?}"
    );
    Ok(())
}

#[laravel::test(app = app_with_mcp)]
async fn tool_schemas_come_from_the_fields(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = token_for("admin@fleet.test", "0").await?;

    let create = tool(&app, &admin, "vehicles_create").await;
    let search = tool(&app, &admin, "vehicles_search").await;
    let remove = tool(&app, &admin, "vehicles_delete").await;
    let action = tool(&app, &admin, "vehicles_take_out_of_rotation").await;

    assert_eq!(create["title"], "Create a vehicle");
    assert_eq!(
        create["description"],
        "Create a vehicle. Required: year, make, model, vin, license_plate, location_id, mileage, fuel_type, seats."
    );
    assert_eq!(
        create["annotations"],
        json!({ "readOnlyHint": false, "destructiveHint": false })
    );
    let schema = &create["inputSchema"];
    assert_eq!(schema["type"], "object");
    assert_eq!(schema["additionalProperties"], false);
    let properties = &schema["properties"];
    assert_eq!(
        properties["year"],
        json!({ "type": "integer", "description": "Year", "minimum": 1990, "maximum": 2100 })
    );
    assert_eq!(
        properties["vin"],
        json!({ "type": "string", "description": "VIN", "maxLength": 17 })
    );
    assert_eq!(
        properties["location_id"],
        json!({ "type": "integer", "description": "The id of a location." })
    );
    assert_eq!(
        properties["color"],
        json!({ "type": "string", "description": "Color", "pattern": "^#[0-9a-fA-F]{6}$" })
    );
    assert_eq!(
        properties["features"],
        json!({ "type": "array", "description": "Features", "items": { "type": "string" } })
    );
    assert_eq!(properties["notes"], json!({ "type": "string", "description": "Notes" }));
    assert_eq!(properties["fuel_type"]["type"], "string");
    assert!(!properties["fuel_type"]["enum"].as_array().expect("an enum").is_empty());
    for missing in ["photos", "registration", "status", "updated_at", "id"] {
        assert!(
            properties.get(missing).is_none(),
            "{missing} shouldn't be in the create schema"
        );
    }
    assert_eq!(schema["required"].as_array().map(Vec::len), Some(9));
    assert_eq!(schema["required"][0], "year");

    let filters = &search["inputSchema"]["properties"]["filters"]["properties"];
    for name in [
        "location_id",
        "fuel_type",
        "status",
        "available_from",
        "available_to",
        "feature",
    ] {
        assert!(filters.get(name).is_some(), "search filters {filters} lack {name}");
    }
    assert_eq!(
        remove["annotations"],
        json!({ "readOnlyHint": false, "destructiveHint": true })
    );
    assert_eq!(
        search["annotations"],
        json!({ "readOnlyHint": true, "destructiveHint": false })
    );
    assert_eq!(action["title"], "Take out of rotation");
    assert_eq!(action["inputSchema"]["properties"]["ids"]["type"], "array");
    assert_eq!(action["inputSchema"]["properties"]["ids"]["minItems"], 1);
    Ok(())
}

#[laravel::test(app = app_with_mcp)]
async fn search_tool_keeps_to_the_scope_and_filters(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = user("coordinator@acme.test").await?;
    let token = token_for("coordinator@acme.test", "1").await?;

    let all = succeeded(call(&app, &token, "vehicles_search", json!({})).await);
    let electric = succeeded(
        call(
            &app,
            &token,
            "vehicles_search",
            json!({ "search": "o", "filters": { "fuel_type": "ev" } }),
        )
        .await,
    );

    let block = &all[0];
    assert_eq!(block["type"], "records");
    assert_eq!(block["resource"], "vehicles");
    assert_eq!(
        block["total"].as_u64(),
        Some(index_total(&app, &coordinator, "/admin/resources/vehicles").await)
    );
    assert_eq!(block["per_page"], 25);
    assert_eq!(block["page"], 1);
    assert!(
        block["records"][0]["title"]
            .as_str()
            .is_some_and(|title| !title.is_empty())
    );
    assert!(!block["records"][0]["values"]["make"].is_null());
    let filtered = index_total(
        &app,
        &coordinator,
        "/admin/resources/vehicles?search=o&filter_fuel_type=ev",
    )
    .await;
    assert_eq!(electric[0]["total"].as_u64(), Some(filtered));
    Ok(())
}

#[laravel::test(app = app_with_mcp)]
async fn get_tool_answers_the_detail_record_in_scope(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let token = token_for("coordinator@acme.test", "1").await?;
    let outside = outside_vehicle(&app).await?;

    let found = succeeded(call(&app, &token, "vehicles_get", json!({ "id": 1 })).await);
    let missing = call(&app, &token, "vehicles_get", json!({ "id": outside })).await;

    let detail = page_at(&app, &admin, "/admin/resources/vehicles/1").await["props"]["record"].clone();
    assert_eq!(found[0]["type"], "record");
    assert_eq!(found[0]["resource"], "vehicles");
    assert_eq!(found[0]["id"], 1);
    assert_eq!(found[0]["title"], detail["title"]);
    assert_eq!(found[0]["values"], detail["values"]);
    let (message, errors) = failure(missing);
    assert_eq!(message, format!("No vehicle has the id {outside}."));
    assert!(errors.is_empty());
    Ok(())
}

#[laravel::test(app = app_with_mcp)]
async fn create_tool_validates_and_saves(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = token_for("admin@fleet.test", "0").await?;
    let viewer = token_for("robert@acme.test", "1").await?;

    let invalid = call(&app, &admin, "drivers_create", json!({ "name": "Sam Reyes" })).await;
    let created = succeeded(
        call(&app, &admin, "drivers_create", json!({ "name": "Sam Reyes", "location_id": 1, "license_number": "IL-D400-9999", "license_expiry": "2030-01-31" })).await,
    );
    let refused = call(&app, &viewer, "vehicles_create", json!({ "year": 2024 })).await;

    let (message, errors) = failure(invalid);
    assert_eq!(message, "The given data was invalid.");
    assert_eq!(
        errors["license_number"],
        json!(["The license number field is required."])
    );
    let driver = Driver::query()
        .filter(Driver::license_number.eq("IL-D400-9999"))
        .first_or_fail()
        .await?;
    assert_eq!(created[0]["text"], format!("Created driver #{}.", driver.id));
    assert_eq!(created[1]["type"], "record");
    assert_eq!(created[1]["id"], driver.id);
    assert_eq!(failure(refused).0, "This action is unauthorized.");
    Ok(())
}

#[laravel::test(app = app_with_mcp)]
async fn update_tool_changes_only_the_given_fields_in_scope(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let token = token_for("coordinator@acme.test", "1").await?;
    let outside = outside_vehicle(&app).await?;
    let before = find_vehicle(1).await?;

    let saved = succeeded(call(&app, &token, "vehicles_update", json!({ "id": 1, "mileage": 9100 })).await);
    let elsewhere = call(&app, &token, "vehicles_update", json!({ "id": outside, "mileage": 5 })).await;
    let no_id = call(&app, &token, "vehicles_update", json!({ "mileage": 5 })).await;
    let text_id = call(&app, &token, "vehicles_update", json!({ "id": "abc" })).await;
    let wrong = call(
        &app,
        &token,
        "vehicles_update",
        json!({ "id": 1, "mileage": "lots", "colour": "red" }),
    )
    .await;

    let after = find_vehicle(1).await?;
    assert_eq!(saved[0]["text"], "Saved vehicle #1.");
    assert_eq!(after.mileage, 9100);
    assert_eq!(after.make, before.make);
    assert_eq!(failure(elsewhere).0, format!("No vehicle has the id {outside}."));
    assert_eq!(failure(no_id).1["id"], json!(["The id field is required."]));
    assert_eq!(
        failure(text_id).1["id"],
        json!(["The id field must be a whole number."])
    );
    let (_, errors) = failure(wrong);
    assert_eq!(errors["mileage"], json!(["The mileage field must be a whole number."]));
    assert_eq!(errors["colour"], json!(["Vehicle has no editable field \"colour\"."]));
    assert_eq!(find_vehicle(1).await?.mileage, 9100);
    Ok(())
}

#[laravel::test(app = app_with_mcp)]
async fn delete_tool_removes_the_record(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let token = token_for("admin@fleet.test", "0").await?;
    let created = succeeded(
        call(&app, &token, "drivers_create", json!({ "name": "Sam Reyes", "location_id": 1, "license_number": "IL-D400-9999", "license_expiry": "2030-01-31" })).await,
    );
    let id = created[1]["id"].as_u64().expect("an id");

    let removed = succeeded(call(&app, &token, "drivers_delete", json!({ "id": id })).await);
    let again = call(&app, &token, "drivers_get", json!({ "id": id })).await;

    assert_eq!(
        removed,
        [json!({ "type": "text", "text": format!("Deleted driver #{id}.") })]
    );
    assert_eq!(failure(again).0, format!("No driver has the id {id}."));
    Ok(())
}

#[laravel::test(app = app_with_mcp)]
async fn action_tool_runs_the_action(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let token = token_for("admin@fleet.test", "0").await?;

    let ran = succeeded(
        call(
            &app,
            &token,
            "vehicles_take_out_of_rotation",
            json!({ "ids": [3], "from": "2027-02-01", "until": "2027-02-03", "reason": "cleaning" }),
        )
        .await,
    );
    let empty = call(
        &app,
        &token,
        "vehicles_take_out_of_rotation",
        json!({ "ids": [], "from": "2027-02-01", "until": "2027-02-03", "reason": "cleaning" }),
    )
    .await;

    assert_eq!(ran[0]["type"], "text");
    assert!(ran[0]["text"].as_str().is_some_and(|text| !text.is_empty()));
    let (message, errors) = failure(empty);
    assert_eq!(message, "The given data was invalid.");
    assert!(errors.contains_key("ids"));
    Ok(())
}

#[laravel::test(app = app_with_mcp)]
async fn tool_writes_are_logged_as_mcp(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let token = token_for("admin@fleet.test", "0").await?;

    succeeded(call(&app, &token, "vehicles_update", json!({ "id": 1, "mileage": 9100 })).await);

    let logged = Activity::query().order_by(Activity::id).get().await?;
    let last = logged.last().expect("an activity");
    assert_eq!(last.event.as_deref(), Some("updated"));
    assert_eq!(last.properties["source"], "mcp");
    assert_eq!(last.properties["tool"], "vehicles_update");
    Ok(())
}

#[laravel::test(app = app_with_mcp)]
async fn action_runs_through_a_tool_are_logged_as_mcp(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let token = token_for("admin@fleet.test", "0").await?;

    succeeded(
        call(
            &app,
            &token,
            "vehicles_take_out_of_rotation",
            json!({ "ids": [3], "from": "2027-02-01", "until": "2027-02-03", "reason": "cleaning" }),
        )
        .await,
    );

    let logged = Activity::query().order_by(Activity::id).get().await?;
    let run = logged
        .iter()
        .find(|entry| entry.event.as_deref() == Some("run"))
        .expect("a run entry");
    assert_eq!(run.properties["source"], "mcp");
    assert_eq!(run.properties["tool"], "vehicles_take_out_of_rotation");
    Ok(())
}
