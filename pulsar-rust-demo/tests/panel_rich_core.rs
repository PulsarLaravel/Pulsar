use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use laravel::auth::Access;
use laravel::db::{Builder, Values};
use laravel::testing::prelude::*;
use panel::{Field, Resource};
use serde_json::{Value, json};

use app::admin::CompaniesResource;
use app::models::{Company, User};
use app::seeders;

static LABELS: LazyLock<Mutex<HashMap<u64, Vec<String>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn saved_labels(company: u64) -> Vec<String> {
    LABELS
        .lock()
        .expect("the label lock")
        .get(&company)
        .cloned()
        .unwrap_or_default()
}

struct RichCompanies;

impl Resource for RichCompanies {
    type Model = Company;
    type User = User;

    const KEY: &'static str = "companies";
    const LABEL: &'static str = "Companies";
    const NAME: &'static str = "Company";

    fn fields() -> Vec<Field<Company, User>> {
        let mut fields = CompaniesResource::fields();
        fields.push(Field::tags(
            "Labels",
            "labels",
            |_user: User| async { Ok(vec!["Airport".to_owned(), "Chauffeur".to_owned()]) },
            |_user: User, company: Company| async move { Ok(saved_labels(company.id)) },
            |_user: User, company: Company, names: Vec<String>| async move {
                LABELS.lock().expect("the label lock").insert(company.id, names);
                Ok(())
            },
        ));
        fields.push(Field::markdown("Notes", Company::notes));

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

    async fn defaults(user: &User, values: Values) -> laravel::Result<Values> {
        CompaniesResource::defaults(user, values).await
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

fn rich_panel() -> panel::PanelServiceProvider<User> {
    panel::PanelServiceProvider::new()
        .name("Fleet Rust")
        .replacing_inertia::<app::http::middleware::HandleInertiaRequests>()
        .resource::<app::admin::VehiclesResource>()
        .resource::<RichCompanies>()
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
}

fn app_with_rich_companies() -> Application {
    app::testing::configure_with(rich_panel()).create()
}

fn app_with_a_renderer() -> Application {
    app::testing::configure_with(
        rich_panel().markdown_renderer(|source: String| async move { Ok(format!("<p>{}</p>", source.to_uppercase())) }),
    )
    .create()
}

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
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

fn values_of(page: &Value) -> Value {
    if page["props"]["record"].is_object() {
        return page["props"]["record"]["values"].clone();
    }

    page["props"]["values"].clone()
}

fn descriptor(page: &Value, attribute: &str) -> Value {
    page["props"]["fields"]
        .as_array()
        .expect("fields are a list")
        .iter()
        .find(|field| field["attribute"] == attribute)
        .cloned()
        .unwrap_or(Value::Null)
}

#[laravel::test(app = app_with_rich_companies)]
async fn tags_are_trimmed_deduped_saved_and_loaded(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.put("/admin/resources/companies/1")
        .acting_as(&admin)
        .json(json!({ "labels": [" Airport ", "", "Airport", "Night shift"] }))
        .await
        .assert_redirect_to("/admin/resources/companies/1");

    let page = page_at(&app, &admin, "/admin/resources/companies/1").await;
    assert_eq!(values_of(&page)["labels"], json!(["Airport", "Night shift"]));
    assert_eq!(descriptor(&page, "labels")["component"], "tags");
    assert_eq!(descriptor(&page, "labels")["visibility"]["index"], false);
    Ok(())
}

#[laravel::test(app = app_with_rich_companies)]
async fn tags_reject_long_names_and_too_many_tags(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let many: Vec<String> = (0..21).map(|index| format!("label {index}")).collect();

    let long = app
        .put("/admin/resources/companies/2")
        .acting_as(&admin)
        .json(json!({ "labels": ["x".repeat(51)] }))
        .await;
    let crowded = app
        .put("/admin/resources/companies/2")
        .acting_as(&admin)
        .json(json!({ "labels": many }))
        .await;
    app.put("/admin/resources/companies/2")
        .acting_as(&admin)
        .json(json!({ "labels": "Airport" }))
        .await
        .assert_status(422);

    long.assert_status(422);
    crowded.assert_status(422);
    assert!(
        long.text().contains("Each tag may not be longer than 50 characters."),
        "{}",
        long.text()
    );
    assert!(
        crowded.text().contains("There may not be more than 20 tags."),
        "{}",
        crowded.text()
    );
    assert!(saved_labels(2).is_empty());
    Ok(())
}

#[laravel::test(app = app_with_rich_companies)]
async fn a_tags_field_starts_empty_on_the_create_form(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let page = page_at(&app, &admin, "/admin/resources/companies/new").await;

    assert_eq!(values_of(&page)["labels"], json!([]));
    assert_eq!(
        descriptor(&page, "labels")["options"],
        json!([{ "value": "Airport", "label": "Airport" }, { "value": "Chauffeur", "label": "Chauffeur" }])
    );
    Ok(())
}

#[laravel::test(app = app_with_a_renderer)]
async fn markdown_detail_is_rendered_and_the_form_keeps_the_source(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    app.put("/admin/resources/companies/1")
        .acting_as(&admin)
        .json(json!({ "notes": "net 30" }))
        .await
        .assert_redirect_to("/admin/resources/companies/1");

    let detail = page_at(&app, &admin, "/admin/resources/companies/1").await;
    let form = page_at(&app, &admin, "/admin/resources/companies/1/edit").await;

    assert_eq!(values_of(&detail)["notes"], "<p>NET 30</p>");
    assert_eq!(descriptor(&detail, "notes")["rendered"], true);
    assert_eq!(descriptor(&detail, "notes")["visibility"]["index"], false);
    assert_eq!(values_of(&form)["notes"], "net 30");
    Ok(())
}

#[laravel::test(app = app_with_rich_companies)]
async fn markdown_without_a_renderer_shows_the_source(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    app.put("/admin/resources/companies/1")
        .acting_as(&admin)
        .json(json!({ "notes": "## net 30" }))
        .await
        .assert_redirect_to("/admin/resources/companies/1");

    let detail = page_at(&app, &admin, "/admin/resources/companies/1").await;

    assert_eq!(values_of(&detail)["notes"], "## net 30");
    assert_eq!(descriptor(&detail, "notes")["rendered"], false);
    Ok(())
}
