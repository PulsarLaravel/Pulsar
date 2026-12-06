use laravel::testing::prelude::*;
use panel::permission::{Config, Mode, Permissions};
use serde_json::{Value, json};
use spatie_permission::{Registrar, TeamRole};

use app::admin::FleetPermissions;
use app::models::User;
use app::seeders;

const ESCALATION: &str = "You can't grant permissions you don't have.";

struct CodeMode;

impl Permissions for CodeMode {
    type User = User;
    type Role = TeamRole;

    fn config() -> Config {
        FleetPermissions::config().mode(Mode::Code)
    }
}

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

fn in_team(team: Option<&str>) -> Value {
    json!({ "panel": { "team": team } })
}

async fn page(app: &Application, user: &User, path: &str, team: Option<&str>) -> Value {
    let response = app
        .get(path)
        .acting_as(user)
        .with_session(in_team(team))
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;
    assert_eq!(response.status(), 200, "{path} is not OK");
    let page: Value = serde_json::from_str(&response.text()).expect("a page object");

    page["props"].clone()
}

fn rows_of(props: &Value) -> Vec<Value> {
    props["rows"].as_array().cloned().unwrap_or_default()
}

fn team_options_of(props: &Value) -> Vec<String> {
    props["team"]["options"]
        .as_array()
        .expect("the team is an object with options")
        .iter()
        .map(|option| option["label"].as_str().unwrap_or_default().to_owned())
        .collect()
}

fn navigation_keys_of(props: &Value) -> Vec<String> {
    props["navigation"]
        .as_array()
        .expect("navigation is a list")
        .iter()
        .map(|item| item["key"].as_str().unwrap_or_default().to_owned())
        .collect()
}

async fn id_in(table: &str, name: &str) -> laravel::Result<u64> {
    let ids: Vec<u64> = laravel::db::table(table)
        .filter(laravel::db::col("name").eq(name))
        .pluck("id")
        .await?;
    assert_eq!(ids.len(), 1, "{table} named {name}: {ids:?}");

    Ok(ids[0])
}

async fn registrar() -> laravel::Result<laravel::container::Inject<Registrar<TeamRole>>> {
    laravel::resolve::<Registrar<TeamRole>>().await
}

async fn grant_acme_role(email: Option<&str>, name: &str, permissions: &[&str]) -> laravel::Result<()> {
    let registrar = registrar().await?;
    let role = registrar.create_role(name, "web", Some("1")).await?;
    registrar
        .role(&role)
        .await?
        .sync_permissions(permissions.iter().copied())
        .await?;
    let Some(email) = email else {
        return Ok(());
    };

    registrar
        .for_model(&user(email).await?)?
        .for_team("1")?
        .assign_role(name)
        .await
}

fn validate_against(schema: &str, props: &Value) {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
    let mut child = std::process::Command::new("node")
        .arg(format!("{root}/scripts/validate-protocol.cjs"))
        .arg(root)
        .arg(schema)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("node runs the protocol validator");
    use std::io::Write;
    child
        .stdin
        .take()
        .expect("stdin is piped")
        .write_all(props.to_string().as_bytes())
        .expect("the props are written");
    let output = child.wait_with_output().expect("the validator finishes");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));

    let result: Value = serde_json::from_slice(&output.stdout).expect("the validator prints JSON");
    assert_eq!(result["ok"], true, "props do not match {schema}: {}", result["errors"]);
}

#[laravel::test]
async fn super_admin_sees_roles_permissions_and_every_company(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let props = page(&app, &user("admin@fleet.test").await?, "/admin", None).await;

    assert_eq!(
        team_options_of(&props),
        [
            "All companies",
            "Acme Holdings",
            "Globex Corporation",
            "Initech Partners"
        ]
    );
    let keys = navigation_keys_of(&props);
    for key in ["roles", "permissions", "users"] {
        assert!(keys.contains(&key.to_owned()), "navigation {keys:?} lacks {key}");
    }
    validate_against("dashboard", &props);
    Ok(())
}

#[laravel::test]
async fn coordinator_switcher_offers_only_acme(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let props = page(&app, &user("coordinator@acme.test").await?, "/admin", None).await;

    assert_eq!(team_options_of(&props), ["Acme Holdings"]);
    Ok(())
}

#[laravel::test]
async fn coordinator_cant_switch_to_the_system_team(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    app.post("/admin/team")
        .acting_as(&user("coordinator@acme.test").await?)
        .json(json!({ "team": "0" }))
        .await
        .assert_invalid_messages(&[("team", "Choose one of your teams.")]);
    Ok(())
}

#[laravel::test]
async fn an_executive_without_roles_is_kept_out(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let response = app.get("/admin").acting_as(&user("jane@acme.test").await?).await;

    assert_eq!(response.status(), 403);
    Ok(())
}

#[laravel::test]
async fn viewer_can_view_vehicles_but_not_change_them(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let viewer = user("robert@acme.test").await?;

    let props = page(&app, &viewer, "/admin/resources/vehicles", None).await;

    assert_eq!(props["resource"]["can_create"], false);
    let rows = rows_of(&props);
    assert!(!rows.is_empty(), "the viewer sees no vehicles");
    for row in rows {
        assert_eq!(row["can"]["update"], false, "row {}", row["id"]);
        assert_eq!(row["can"]["delete"], false, "row {}", row["id"]);
    }
    let response = app.get("/admin/resources/vehicles/new").acting_as(&viewer).await;
    assert_eq!(response.status(), 403);
    Ok(())
}

#[laravel::test]
async fn a_super_admin_role_held_in_a_company_grants_nothing(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let jane = user("jane@acme.test").await?;
    registrar()
        .await?
        .for_model(&jane)?
        .for_team("1")?
        .assign_role("super-admin")
        .await?;

    let props = page(&app, &jane, "/admin", None).await;

    assert_eq!(team_options_of(&props), ["Acme Holdings"]);
    let response = app.get("/admin/resources/vehicles").acting_as(&jane).await;
    assert_eq!(response.status(), 403);
    Ok(())
}

#[laravel::test]
async fn code_roles_and_generated_permissions_are_locked(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let fleet_manager = id_in("roles", "fleet-manager").await?;
    let view_vehicles = id_in("permissions", "view vehicles").await?;
    let viewer = id_in("roles", "viewer").await?;

    let renamed = app
        .put(format!("/admin/resources/roles/{fleet_manager}"))
        .acting_as(&admin)
        .json(json!({ "name": "fleet-boss" }))
        .await;
    assert_eq!(renamed.status(), 403);
    let deleted = app
        .delete(format!("/admin/resources/permissions/{view_vehicles}"))
        .acting_as(&admin)
        .header("accept", "application/json")
        .await;
    assert_eq!(deleted.status(), 403);
    app.put(format!("/admin/resources/roles/{viewer}"))
        .acting_as(&admin)
        .with_session(in_team(Some("1")))
        .json(json!({ "permissions": ["view vehicles", "update vehicles"] }))
        .await
        .assert_redirect_to(format!("/admin/resources/roles/{viewer}"));
    Ok(())
}

#[laravel::test]
async fn roles_show_where_theyre_managed(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let props = page(&app, &user("admin@fleet.test").await?, "/admin/resources/roles", None).await;

    let managed: std::collections::HashMap<String, Value> = rows_of(&props)
        .iter()
        .map(|row| {
            (
                row["values"]["name"].as_str().unwrap_or_default().to_owned(),
                row["values"]["managed"].clone(),
            )
        })
        .collect();
    assert_eq!(managed.get("fleet-manager"), Some(&json!("code")));
    assert_eq!(managed.get("super-admin"), Some(&json!("code")));
    assert!(
        !managed.contains_key("viewer"),
        "the system team lists Acme's viewer: {managed:?}"
    );
    validate_against("resource-index", &props);
    Ok(())
}

#[laravel::test]
async fn acme_lists_global_and_acme_roles_but_not_super_admin(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let props = page(
        &app,
        &user("admin@fleet.test").await?,
        "/admin/resources/roles",
        Some("1"),
    )
    .await;

    let mut names: Vec<String> = rows_of(&props)
        .iter()
        .map(|row| row["values"]["name"].as_str().unwrap_or_default().to_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["fleet-manager", "viewer"]);
    Ok(())
}

#[laravel::test]
async fn users_are_scoped_to_the_company(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let props = page(
        &app,
        &user("coordinator@acme.test").await?,
        "/admin/resources/users",
        None,
    )
    .await;

    let mut ids: Vec<u64> = rows_of(&props).iter().filter_map(|row| row["id"].as_u64()).collect();
    ids.sort_unstable();
    assert_eq!(ids, [2, 3, 4, 5]);
    Ok(())
}

#[laravel::test]
async fn user_form_offers_acme_roles_without_super_admin(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let props = page(
        &app,
        &user("coordinator@acme.test").await?,
        "/admin/resources/users/3/edit",
        None,
    )
    .await;

    let field = props["fields"]
        .as_array()
        .and_then(|fields| fields.iter().find(|field| field["attribute"] == "roles"))
        .expect("the form has a roles field");
    let offered: Vec<&str> = field["options"]
        .as_array()
        .expect("the roles field has options")
        .iter()
        .filter_map(|option| option["value"].as_str())
        .collect();
    assert_eq!(offered, ["fleet-manager", "viewer"]);
    validate_against("resource-form", &props);
    Ok(())
}

#[laravel::test]
async fn coordinator_cant_assign_a_role_carrying_permissions_they_lack(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    grant_acme_role(None, "auditor", &["view vehicles", "delete roles"]).await?;

    app.put("/admin/resources/users/3")
        .acting_as(&user("coordinator@acme.test").await?)
        .json(json!({ "roles": ["auditor"] }))
        .await
        .assert_invalid_messages(&[("roles", ESCALATION)]);
    Ok(())
}

#[laravel::test]
async fn coordinator_can_assign_a_role_they_fully_hold(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    app.put("/admin/resources/users/3")
        .acting_as(&user("coordinator@acme.test").await?)
        .json(json!({ "roles": ["viewer"] }))
        .await
        .assert_redirect_to("/admin/resources/users/3");

    let held = registrar()
        .await?
        .for_model(&user("jane@acme.test").await?)?
        .for_team("1")?
        .get_role_names()
        .await?;
    assert_eq!(held, ["viewer"]);
    Ok(())
}

#[laravel::test]
async fn coordinator_cant_tick_a_permission_they_lack(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    grant_acme_role(
        Some("coordinator@acme.test"),
        "role-editor",
        &["view roles", "update roles"],
    )
    .await?;
    let viewer = id_in("roles", "viewer").await?;

    app.put(format!("/admin/resources/roles/{viewer}"))
        .acting_as(&user("coordinator@acme.test").await?)
        .json(json!({ "permissions": ["view vehicles", "delete roles"] }))
        .await
        .assert_invalid_messages(&[("permissions", ESCALATION)]);
    Ok(())
}

fn app_in_code_mode() -> Application {
    app::testing::configure_with(app::panel_with::<CodeMode>()).create()
}

#[laravel::test(app = app_in_code_mode)]
async fn code_mode_locks_roles_and_permissions(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let form = app.get("/admin/resources/roles/new").acting_as(&admin).await;
    assert_eq!(form.status(), 403);
    let created = app
        .post("/admin/resources/permissions")
        .acting_as(&admin)
        .json(json!({ "name": "export vehicles" }))
        .await;
    assert_eq!(created.status(), 403);
    let viewer = id_in("roles", "viewer").await?;
    let renamed = app
        .put(format!("/admin/resources/roles/{viewer}"))
        .acting_as(&admin)
        .with_session(in_team(Some("1")))
        .json(json!({ "name": "watcher" }))
        .await;
    assert_eq!(renamed.status(), 403);
    Ok(())
}

#[laravel::test]
async fn sync_is_idempotent_and_never_deletes(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    registrar()
        .await?
        .find_or_create_permission("export vehicles", "web")
        .await?;
    let before = laravel::db::table("permissions").count().await?;
    let names = app::panel().permission_names();

    for _ in 0..2 {
        panel::permission::sync::<FleetPermissions>(&names).await?;
    }

    assert_eq!(laravel::db::table("permissions").count().await?, before);
    id_in("permissions", "export vehicles").await?;
    Ok(())
}

#[laravel::test]
async fn a_user_without_a_company_lists_an_empty_company(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let props = page(&app, &user("admin@fleet.test").await?, "/admin/resources/users", None).await;

    let ada = rows_of(&props)
        .into_iter()
        .find(|row| row["id"] == 1)
        .expect("Ada is listed");
    assert_eq!(ada["values"]["company_id"], Value::Null);
    validate_against("resource-index", &props);
    Ok(())
}

#[laravel::test]
async fn a_company_cant_change_a_role_shared_by_every_team(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    registrar().await?.create_role("auditor", "web", None).await?;
    grant_acme_role(
        Some("coordinator@acme.test"),
        "role-editor",
        &["view roles", "update roles", "delete roles"],
    )
    .await?;
    let auditor = id_in("roles", "auditor").await?;
    let coordinator = user("coordinator@acme.test").await?;

    let updated = app
        .put(format!("/admin/resources/roles/{auditor}"))
        .acting_as(&coordinator)
        .json(json!({ "permissions": ["view vehicles"] }))
        .await;
    assert_eq!(updated.status(), 403);
    let deleted = app
        .delete(format!("/admin/resources/roles/{auditor}"))
        .acting_as(&coordinator)
        .header("accept", "application/json")
        .await;
    assert_eq!(deleted.status(), 403);
    app.put(format!("/admin/resources/roles/{auditor}"))
        .acting_as(&user("admin@fleet.test").await?)
        .json(json!({ "permissions": ["view vehicles"] }))
        .await
        .assert_redirect_to(format!("/admin/resources/roles/{auditor}"));
    Ok(())
}

#[laravel::test]
async fn a_company_cant_change_permissions_shared_by_every_team(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    registrar()
        .await?
        .find_or_create_permission("export vehicles", "web")
        .await?;
    grant_acme_role(
        Some("coordinator@acme.test"),
        "permission-editor",
        &["view permissions", "create permissions", "delete permissions"],
    )
    .await?;
    let export = id_in("permissions", "export vehicles").await?;
    let coordinator = user("coordinator@acme.test").await?;

    let deleted = app
        .delete(format!("/admin/resources/permissions/{export}"))
        .acting_as(&coordinator)
        .header("accept", "application/json")
        .await;
    assert_eq!(deleted.status(), 403);
    let created = app
        .post("/admin/resources/permissions")
        .acting_as(&coordinator)
        .json(json!({ "name": "import vehicles" }))
        .await;
    assert_eq!(created.status(), 403);
    Ok(())
}
