use laravel::db::col;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use app::models::User;
use app::seeders;

fn app_with_mcp() -> Application {
    app::testing::configure_with(app::panel().mcp()).create()
}

fn app_without_mcp() -> Application {
    app::testing::configure_with(app::panel_with::<app::admin::FleetPermissions>()).create()
}

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

async fn token_for(email: &str, team: &str) -> laravel::Result<String> {
    let owner = user(email).await?;
    panel::issue_token(&owner.id.to_string(), Some(team), "Test").await
}

async fn token_count() -> laravel::Result<usize> {
    let hashes: Vec<String> = laravel::db::table("panel_tokens").pluck("token_hash").await?;

    Ok(hashes.len())
}

fn rpc(method: &str, params: Option<Value>) -> Value {
    let mut message = json!({ "jsonrpc": "2.0", "id": 1, "method": method });
    if let Some(params) = params {
        message["params"] = params;
    }

    message
}

async fn mcp(app: &Application, token: &str, body: Value) -> TestResponse {
    app.post("/admin/mcp")
        .header("authorization", format!("Bearer {token}"))
        .json(body)
        .await
}

async fn mcp_raw(app: &Application, token: &str, body: &str) -> TestResponse {
    app.post("/admin/mcp")
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", "application/json")
        .body(body.to_owned())
        .await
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

#[laravel::test(app = app_with_mcp)]
async fn tokens_page_issues_lists_and_revokes(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let created = app
        .post("/admin/tokens")
        .acting_as(&admin)
        .from("/admin/tokens")
        .json(json!({ "name": "Laptop" }))
        .await;
    assert_eq!(created.status(), 302, "{}", created.text());
    let page = app
        .get("/admin/tokens")
        .acting_as(&admin)
        .with_cookies_from(&created)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;
    let payload: Value = serde_json::from_str(&page.text()).expect("a page object");

    let plain = payload["flash"]["token"].as_str().unwrap_or_default().to_owned();
    assert!(
        plain.starts_with("panel_") && plain.len() == 46,
        "flash token = {plain}"
    );
    assert!(
        plain[6..]
            .chars()
            .all(|character| character.is_ascii_hexdigit() && !character.is_ascii_uppercase())
    );
    let hashes: Vec<String> = laravel::db::table("panel_tokens").pluck("token_hash").await?;
    let digest: String = Sha256::digest(plain.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(hashes, [digest]);
    let owners: Vec<String> = laravel::db::table("panel_tokens").pluck("user_id").await?;
    assert_eq!(owners, [admin.id.to_string()]);
    assert_eq!(payload["component"], "Panel/Tokens");
    let listed = payload["props"]["tokens"].as_array().expect("tokens").clone();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0]["name"], "Laptop");
    assert_eq!(listed[0]["team"], "All companies");
    assert_eq!(listed[0]["last_used_at"], Value::Null);
    assert!(
        payload["props"]["mcp_url"]
            .as_str()
            .unwrap_or_default()
            .ends_with("/admin/mcp")
    );

    let id = listed[0]["id"].as_u64().expect("an id");
    let revoked = app
        .delete(format!("/admin/tokens/{id}"))
        .acting_as(&admin)
        .from("/admin/tokens")
        .await;
    assert_eq!(revoked.status(), 302);
    assert_eq!(token_count().await?, 0);
    Ok(())
}

#[laravel::test(app = app_with_mcp)]
async fn tokens_need_a_name_of_at_most_sixty_characters(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let blank = app
        .post("/admin/tokens")
        .acting_as(&admin)
        .header("accept", "application/json")
        .json(json!({ "name": " " }))
        .await;
    let long = app
        .post("/admin/tokens")
        .acting_as(&admin)
        .header("accept", "application/json")
        .json(json!({ "name": "x".repeat(61) }))
        .await;

    assert_eq!(blank.status(), 422);
    assert!(blank.text().contains("The name field is required."), "{}", blank.text());
    assert!(
        long.text()
            .contains("The name field must not be greater than 60 characters."),
        "{}",
        long.text()
    );
    assert_eq!(token_count().await?, 0);
    Ok(())
}

#[laravel::test(app = app_with_mcp)]
async fn an_admin_can_only_revoke_their_own_tokens(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    token_for("coordinator@acme.test", "1").await?;
    let ids: Vec<i64> = laravel::db::table("panel_tokens").pluck("id").await?;

    app.delete(format!("/admin/tokens/{}", ids[0]))
        .acting_as(&admin)
        .await
        .assert_status(404);
    let page = page_at(&app, &admin, "/admin/tokens").await;

    assert_eq!(token_count().await?, 1);
    assert_eq!(page["props"]["tokens"], json!([]));
    Ok(())
}

#[laravel::test(app = app_without_mcp)]
async fn tokens_and_mcp_need_mcp_enabled(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.get("/admin/tokens").acting_as(&admin).await.assert_status(404);
    mcp(&app, &format!("panel_{}", "0".repeat(40)), rpc("ping", None))
        .await
        .assert_status(404);
    let page = page_at(&app, &admin, "/admin").await;
    assert_eq!(page["props"]["panel"]["tokens_url"], Value::Null);
    Ok(())
}

#[laravel::test(app = app_with_mcp)]
async fn shared_props_link_the_tokens_page(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let page = page_at(&app, &admin, "/admin").await;

    assert_eq!(page["props"]["panel"]["tokens_url"], "/admin/tokens");
    Ok(())
}

#[laravel::test(app = app_with_mcp)]
async fn mcp_needs_a_valid_token(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let token = token_for("admin@fleet.test", "0").await?;

    let missing = app.post("/admin/mcp").json(rpc("ping", None)).await;
    let wrong = mcp(&app, &format!("panel_{}", "0".repeat(40)), rpc("ping", None)).await;
    assert_eq!(missing.status(), 401);
    assert_eq!(wrong.status(), 401);
    assert_eq!(missing.header("www-authenticate"), Some("Bearer"));
    assert_eq!(wrong.header("www-authenticate"), Some("Bearer"));

    mcp(&app, &token, rpc("ping", None)).await.assert_status(200);
    let used: Vec<Option<String>> = laravel::db::table("panel_tokens")
        .select(["last_used_at"])
        .pluck("last_used_at")
        .await
        .unwrap_or_default();
    let touched = laravel::db::table("panel_tokens")
        .filter(col("last_used_at").is_not_null())
        .count()
        .await?;
    assert!(
        touched == 1 || used.iter().any(Option::is_some),
        "last_used_at wasn't set"
    );

    laravel::db::table("panel_tokens").delete().await?;
    mcp(&app, &token, rpc("ping", None)).await.assert_status(401);
    Ok(())
}

#[laravel::test(app = app_with_mcp)]
async fn mcp_keeps_to_the_gate_and_the_tokens_team(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let outsider = token_for("jane@acme.test", "1").await?;
    let stale = token_for("coordinator@acme.test", "2").await?;
    let good = token_for("coordinator@acme.test", "1").await?;

    mcp(&app, &outsider, rpc("ping", None)).await.assert_status(403);
    mcp(&app, &stale, rpc("ping", None)).await.assert_status(403);
    mcp(&app, &good, rpc("ping", None)).await.assert_status(200);
    Ok(())
}

#[laravel::test(app = app_with_mcp)]
async fn mcp_answers_only_post(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let token = token_for("admin@fleet.test", "0").await?;

    app.get("/admin/mcp")
        .header("authorization", format!("Bearer {token}"))
        .await
        .assert_status(405);
    app.delete("/admin/mcp")
        .header("authorization", format!("Bearer {token}"))
        .await
        .assert_status(405);
    Ok(())
}

#[laravel::test(app = app_with_mcp)]
async fn initialize_negotiates_the_protocol_version(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let token = token_for("admin@fleet.test", "0").await?;

    let known: Value = mcp(
        &app,
        &token,
        rpc(
            "initialize",
            Some(json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" } })),
        ),
    )
    .await
    .json();
    let unknown: Value = mcp(
        &app,
        &token,
        rpc("initialize", Some(json!({ "protocolVersion": "1999-01-01" }))),
    )
    .await
    .json();

    assert_eq!(known["jsonrpc"], "2.0");
    assert_eq!(known["id"], 1);
    assert_eq!(known["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(
        known["result"]["serverInfo"],
        json!({ "name": "Fleet Rust", "version": "0.1.0" })
    );
    assert_eq!(
        known["result"]["capabilities"],
        json!({ "tools": { "listChanged": false } })
    );
    assert_eq!(unknown["result"]["protocolVersion"], "2025-11-25");
    Ok(())
}

#[laravel::test(app = app_with_mcp)]
async fn mcp_answers_ping_notifications_and_errors(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let token = token_for("admin@fleet.test", "0").await?;

    let ping: Value = mcp(&app, &token, json!({ "jsonrpc": "2.0", "id": "abc", "method": "ping" }))
        .await
        .json();
    let notified = mcp(
        &app,
        &token,
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
    )
    .await;
    let listed: Value = mcp(&app, &token, rpc("tools/list", None)).await.json();

    assert_eq!(ping["id"], "abc");
    assert_eq!(ping["result"], json!({}));
    assert_eq!(notified.status(), 202);
    assert_eq!(notified.text(), "");
    assert!(listed["result"]["tools"].is_array());

    let parse = mcp_raw(&app, &token, "{\"jsonrpc\":").await;
    assert_eq!(parse.status(), 400);
    let cases = [
        (
            "batch",
            "[{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}]",
            400,
            -32600,
        ),
        ("no version", "{\"id\":1,\"method\":\"ping\"}", 400, -32600),
        ("not an object", "\"ping\"", 400, -32600),
        (
            "unknown method",
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"resources/list\"}",
            200,
            -32601,
        ),
        (
            "unknown tool",
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"nothing\",\"arguments\":{}}}",
            200,
            -32602,
        ),
        (
            "bad arguments",
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"vehicles_get\",\"arguments\":[1]}}",
            200,
            -32602,
        ),
    ];
    for (name, body, status, code) in cases {
        let response = mcp_raw(&app, &token, body).await;
        assert_eq!(response.status(), status, "{name}: {}", response.text());
        let answer: Value = response.json();
        assert_eq!(answer["error"]["code"], code, "{name}: {answer}");
    }
    Ok(())
}
