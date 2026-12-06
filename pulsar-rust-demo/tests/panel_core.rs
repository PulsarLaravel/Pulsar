use laravel::auth::Access;
use laravel::db::{Builder, Values};
use laravel::testing::prelude::*;
use panel::{Field, Resource, SelectOption, Team};
use serde_json::{Value, json};

use app::admin::CompaniesResource;
use app::models::{Company, User};
use app::seeders;

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

async fn page_at(app: &Application, user: &User, path: &str) -> Value {
    page_in_team(app, user, path, None).await
}

async fn page_in_team(app: &Application, user: &User, path: &str, team: Option<&str>) -> Value {
    let response = app
        .get(path)
        .acting_as(user)
        .with_session(json!({ "panel": { "team": team } }))
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;
    assert_eq!(response.status(), 200, "{path} is not OK");

    serde_json::from_str(&response.text()).expect("a page object")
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

fn company_tags() -> Vec<SelectOption> {
    vec![
        SelectOption::new(json!("airport"), "Airport").group("Service"),
        SelectOption::new(json!("chauffeur"), "Chauffeur").group("Service"),
        SelectOption::new(json!("net-30"), "Net 30").group("Billing"),
    ]
}

fn stored_tags(company: &Company) -> Vec<Value> {
    serde_json::from_str(&company.notes).unwrap_or_default()
}

struct TaggedCompanies;

impl Resource for TaggedCompanies {
    type Model = Company;
    type User = User;

    const KEY: &'static str = "companies";
    const LABEL: &'static str = "Companies";
    const NAME: &'static str = "Company";

    fn fields() -> Vec<Field<Company, User>> {
        let mut fields = CompaniesResource::fields();
        fields.push(Field::checklist(
            "Tags",
            "tags",
            |_user: User| async { Ok(company_tags()) },
            |_user: User, company: Company| async move { Ok(stored_tags(&company)) },
            |_user: User, company: Company, tags: Vec<Value>| async move {
                Company::query()
                    .filter(Company::id.eq(company.id))
                    .update_values(Values::new().set("notes", Value::Array(tags).to_string()))
                    .await?;

                Ok(())
            },
        ));
        fields.push(
            Field::text_input("Shout", "shout").computed(|company: &Company| json!(format!("{}!", company.name))),
        );

        fields
    }

    fn query() -> Builder<Company> {
        CompaniesResource::query()
    }

    fn record_id(company: &Company) -> u64 {
        company.id
    }

    fn title(company: &Company) -> String {
        CompaniesResource::title(company)
    }

    async fn scope(user: &User, query: Builder<Company>) -> laravel::Result<Builder<Company>> {
        CompaniesResource::scope(user, query).await
    }

    async fn defaults(_user: &User, values: Values) -> laravel::Result<Values> {
        Ok(values.set("notes", "Added from the panel"))
    }

    async fn view_any(user: &User) -> laravel::Result<Access> {
        CompaniesResource::view_any(user).await
    }

    async fn create(user: &User) -> laravel::Result<Access> {
        CompaniesResource::create(user).await
    }

    async fn view(user: &User, company: &Company) -> laravel::Result<Access> {
        CompaniesResource::view(user, company).await
    }

    async fn update(user: &User, company: &Company) -> laravel::Result<Access> {
        CompaniesResource::update(user, company).await
    }

    async fn delete(user: &User, company: &Company) -> laravel::Result<Access> {
        CompaniesResource::delete(user, company).await
    }
}

fn tagged_panel() -> panel::PanelServiceProvider<User> {
    panel::PanelServiceProvider::new()
        .name("Fleet Rust")
        .replacing_inertia::<app::http::middleware::HandleInertiaRequests>()
        .resource::<app::admin::VehiclesResource>()
        .resource::<TaggedCompanies>()
        .resource::<app::admin::DriversResource>()
        .resource::<app::admin::LocationsResource>()
        .resource::<app::admin::ReservationsResource>()
        .resource::<app::admin::UnavailabilitiesResource>()
        .resource::<app::admin::UsersResource>()
        .activity::<app::admin::FleetActivity>()
        .tool::<app::admin::FindAvailableVehicles>()
        .permissions::<app::admin::FleetPermissions>()
        .teams(app::admin::teams)
        .gate(|_user: &User| panel::team_id().is_some())
        .share(|_request| {
            Box::pin(async {
                let mut shared = serde_json::Map::new();
                shared.insert("seen_team".to_owned(), json!(panel::team_id()));
                Ok(shared)
            })
        })
}

fn app_with_tags() -> Application {
    app::testing::configure_with(tagged_panel()).create()
}

fn app_with_teams() -> Application {
    app::testing::configure_with(tagged_panel().teams(|_user: User| async {
        let companies = Company::query()
            .filter(Company::id.le(2_u64))
            .filter(Company::notes.ne("hidden"))
            .order_by("id")
            .get()
            .await?;

        Ok(companies
            .into_iter()
            .map(|company| Team::new(company.id.to_string(), company.name))
            .collect())
    }))
    .create()
}

fn app_with_an_action_gate() -> Application {
    app::testing::configure_with(app::panel().action_gate(
        |_user: User, resource: &'static str, action: &'static str| async move {
            Ok(!(resource == "reservations" && action == "check-in"))
        },
    ))
    .create()
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .expect("a list")
        .iter()
        .map(|item| item.as_str().expect("a string").to_owned())
        .collect()
}

fn row_ids(page: &Value) -> Vec<u64> {
    page["props"]["rows"]
        .as_array()
        .expect("rows is a list")
        .iter()
        .map(|row| row["id"].as_u64().expect("an id"))
        .collect()
}

#[laravel::test(app = app_with_tags)]
async fn checklist_saves_and_loads(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.put("/admin/resources/companies/1")
        .acting_as(&admin)
        .json(json!({ "tags": ["airport", "net-30"] }))
        .await
        .assert_redirect_to("/admin/resources/companies/1");

    let page = page_at(&app, &admin, "/admin/resources/companies/1").await;
    assert_eq!(
        strings(&page["props"]["record"]["values"]["tags"]),
        ["airport", "net-30"]
    );
    validate_against("resource-detail", &page["props"]);
    Ok(())
}

#[laravel::test(app = app_with_tags)]
async fn checklist_descriptor_carries_grouped_options(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let page = page_at(&app, &admin, "/admin/resources/companies/1/edit").await;
    let tags = page["props"]["fields"]
        .as_array()
        .expect("fields is a list")
        .iter()
        .find(|field| field["attribute"] == "tags")
        .expect("a tags field")
        .clone();

    assert_eq!(tags["component"], "checklist");
    assert_eq!(tags["visibility"]["index"], false);
    assert_eq!(
        tags["options"][0],
        json!({ "value": "airport", "label": "Airport", "group": "Service" })
    );
    assert_eq!(page["props"]["values"]["tags"], json!([]));
    validate_against("resource-form", &page["props"]);
    Ok(())
}

#[laravel::test(app = app_with_tags)]
async fn checklist_rejects_values_that_arent_options(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.put("/admin/resources/companies/1")
        .acting_as(&admin)
        .json(json!({ "tags": ["airport", "yacht"] }))
        .await
        .assert_invalid_messages(&[("tags", "The selected tags is invalid.")]);

    assert!(stored_tags(&Company::find_or_fail(1_u64).await?).is_empty());
    Ok(())
}

#[laravel::test(app = app_with_tags)]
async fn computed_field_shows_on_the_index_and_isnt_editable(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let page = page_at(&app, &admin, "/admin/resources/companies").await;
    let row = &page["props"]["rows"][0]["values"];
    assert_eq!(
        row["shout"],
        json!(format!("{}!", row["name"].as_str().expect("a name")))
    );

    app.put("/admin/resources/companies/1")
        .acting_as(&admin)
        .json(json!({ "shout": "no" }))
        .await
        .assert_invalid(&["shout"]);
    Ok(())
}

#[laravel::test(app = app_with_tags)]
async fn defaults_apply_on_create(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.post("/admin/resources/companies")
        .acting_as(&admin)
        .json(json!({ "name": "Hooli" }))
        .await
        .assert_redirect();

    let company = Company::query()
        .filter(Company::name.eq("Hooli"))
        .first_or_fail()
        .await?;
    assert_eq!(company.notes, "Added from the panel");
    Ok(())
}

#[laravel::test(app = app_with_teams)]
async fn teams_default_to_the_first_and_scope_requests(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let page = page_at(&app, &admin, "/admin/resources/companies").await;

    assert_eq!(page["props"]["team"]["current"]["id"], "1");
    assert_eq!(page["props"]["team"]["options"].as_array().map(Vec::len), Some(2));
    assert_eq!(row_ids(&page), [1]);
    assert_eq!(page["props"]["seen_team"], "1");
    validate_against("resource-index", &page["props"]);
    Ok(())
}

#[laravel::test(app = app_with_teams)]
async fn switching_teams_redirects_home(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.post("/admin/team")
        .acting_as(&admin)
        .json(json!({ "team": "2" }))
        .await
        .assert_redirect_to("/admin")
        .assert_session_has("panel.team", "2");
    let page = page_in_team(&app, &admin, "/admin/resources/companies", Some("2")).await;

    assert_eq!(page["props"]["team"]["current"]["id"], "2");
    assert_eq!(row_ids(&page), [2]);
    Ok(())
}

#[laravel::test(app = app_with_teams)]
async fn switching_to_a_team_you_arent_in_is_invalid(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.post("/admin/team")
        .acting_as(&admin)
        .json(json!({ "team": "3" }))
        .await
        .assert_invalid_messages(&[("team", "Choose one of your teams.")]);
    Ok(())
}

#[laravel::test(app = app_with_teams)]
async fn a_stale_team_falls_back_to_the_first(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    Company::query()
        .filter(Company::id.eq(2_u64))
        .update_values(Values::new().set("notes", "hidden"))
        .await?;

    let page = page_in_team(&app, &admin, "/admin", Some("2")).await;

    assert_eq!(page["props"]["team"]["current"]["id"], "1");
    assert_eq!(page["props"]["seen_team"], "1");
    Ok(())
}

fn app_without_teams() -> Application {
    app::testing::configure_with(
        panel::PanelServiceProvider::new()
            .replacing_inertia::<app::http::middleware::HandleInertiaRequests>()
            .resource::<app::admin::VehiclesResource>()
            .gate(|_user: &User| true),
    )
    .create()
}

#[laravel::test(app = app_without_teams)]
async fn a_panel_without_teams_shares_null(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let page = page_at(&app, &admin, "/admin").await;

    assert_eq!(page["props"].get("team"), Some(&Value::Null));
    Ok(())
}

#[laravel::test(app = app_with_an_action_gate)]
async fn the_action_gate_hides_and_blocks_actions(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let page = page_at(&app, &admin, "/admin/resources/reservations/9").await;
    assert!(!strings(&page["props"]["record"]["can"]["actions"]).contains(&"check-in".to_owned()));

    let response = app
        .post("/admin/resources/reservations/actions/check-in")
        .acting_as(&admin)
        .json(json!({ "ids": [9], "odometer": 10, "fuel": 50 }))
        .await;
    assert_eq!(response.status(), 403);
    Ok(())
}
