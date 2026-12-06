use laravel::auth::Access;
use laravel::db::Builder;
use laravel::http::client::Attachment;
use laravel::testing::prelude::*;
use panel::spreadsheet::Cell;
use panel::{ErasedResource, Field, Resource};
use serde_json::{Value, json};

use app::admin::LocationsResource;
use app::models::{Location, User};
use app::seeders;

const ENGLISH: &str = "Meet your driver at door 5E, arrivals level.";
const FRENCH: &str = "Retrouvez votre chauffeur à la porte 5E, niveau des arrivées.";

const REQUIRED: u8 = 0;
const LISTED: u8 = 1;
const NO_LOCALES: u8 = 2;
const SEARCHABLE: u8 = 3;

struct PickupLocations<const MODE: u8>;

impl<const MODE: u8> Resource for PickupLocations<MODE> {
    type Model = Location;
    type User = User;

    const KEY: &'static str = "locations";
    const LABEL: &'static str = "Locations";
    const NAME: &'static str = "Location";

    fn fields() -> Vec<Field<Location, User>> {
        LocationsResource::fields()
            .into_iter()
            .map(|field| {
                if field.attribute != "pickup_instructions" {
                    return field;
                }
                let text = panel::translatable::text("Pickup instructions", Location::pickup_instructions);
                match MODE {
                    LISTED => return text.locales(["en", "fr"]),
                    NO_LOCALES => return text,
                    SEARCHABLE => return text.locales(["en", "fr"]).searchable(),
                    _ => {}
                }

                panel::translatable::markdown("Pickup instructions", Location::pickup_instructions)
                    .locales(["en", "fr"])
                    .max(500)
                    .required()
            })
            .collect()
    }

    fn query() -> Builder<Location> {
        LocationsResource::query()
    }

    fn record_id(location: &Location) -> u64 {
        location.id
    }

    fn title(location: &Location) -> String {
        LocationsResource::title(location)
    }

    async fn scope(user: &User, query: Builder<Location>) -> laravel::Result<Builder<Location>> {
        LocationsResource::scope(user, query).await
    }

    async fn view_any(user: &User) -> laravel::Result<Access> {
        LocationsResource::view_any(user).await
    }

    async fn create(user: &User) -> laravel::Result<Access> {
        LocationsResource::create(user).await
    }

    async fn view(user: &User, location: &Location) -> laravel::Result<Access> {
        LocationsResource::view(user, location).await
    }

    async fn update(user: &User, location: &Location) -> laravel::Result<Access> {
        LocationsResource::update(user, location).await
    }

    async fn delete(user: &User, location: &Location) -> laravel::Result<Access> {
        LocationsResource::delete(user, location).await
    }
}

fn panel_with<const MODE: u8>() -> Application {
    let panel = panel::PanelServiceProvider::new()
        .name("Fleet Rust")
        .replacing_inertia::<app::http::middleware::HandleInertiaRequests>()
        .resource::<app::admin::VehiclesResource>()
        .resource::<app::admin::CompaniesResource>()
        .resource::<app::admin::DriversResource>()
        .resource::<PickupLocations<MODE>>()
        .resource::<app::admin::ReservationsResource>()
        .resource::<app::admin::UnavailabilitiesResource>()
        .resource::<app::admin::UsersResource>()
        .activity::<app::admin::FleetActivity>()
        .tool::<app::admin::FindAvailableVehicles>()
        .permissions::<app::admin::FleetPermissions>()
        .markdown()
        .teams(app::admin::teams)
        .gate(|_user: &User| panel::team_id().is_some());

    app::testing::configure_with(panel).create()
}

fn listed_app() -> Application {
    panel_with::<LISTED>()
}

fn required_app() -> Application {
    panel_with::<REQUIRED>()
}

fn mcp_app() -> Application {
    app::testing::configure_with(app::panel().mcp()).create()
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

async fn stored(id: u64) -> laravel::Result<Value> {
    Ok(Location::find_or_fail(id).await?.pickup_instructions.0)
}

async fn refused(app: &Application, user: &User, value: Value) -> Value {
    let response = app
        .put("/admin/resources/locations/2")
        .acting_as(user)
        .json(json!({ "pickup_instructions": value }))
        .await;
    assert_eq!(response.status(), 422, "{}", response.text());

    response.json()["errors"]["pickup_instructions"].clone()
}

#[laravel::test]
async fn the_detail_page_shows_each_translation_rendered(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let page = page_at(&app, &admin, "/admin/resources/locations/1").await;
    let empty = page_at(&app, &admin, "/admin/resources/locations/2").await;

    let values = &page["props"]["record"]["values"]["pickup_instructions"];
    assert!(
        values["en"]
            .as_str()
            .unwrap_or_default()
            .contains(&format!("<p>{ENGLISH}</p>")),
        "{values}"
    );
    assert!(
        values["fr"]
            .as_str()
            .unwrap_or_default()
            .contains(&format!("<p>{FRENCH}</p>")),
        "{values}"
    );
    let descriptor = page["props"]["fields"]
        .as_array()
        .expect("fields")
        .iter()
        .find(|field| field["attribute"] == "pickup_instructions")
        .cloned()
        .expect("the field");
    assert_eq!(descriptor["locales"], json!(["en", "fr"]));
    assert_eq!(
        empty["props"]["record"]["values"]["pickup_instructions"],
        json!({ "en": "", "fr": "" })
    );
    Ok(())
}

#[laravel::test]
async fn the_form_gets_each_translations_source(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let page = page_at(&app, &admin, "/admin/resources/locations/1/edit").await;

    assert_eq!(
        page["props"]["values"]["pickup_instructions"],
        json!({ "en": ENGLISH, "fr": FRENCH })
    );
    Ok(())
}

#[laravel::test]
async fn saving_translations_drops_empty_ones_and_never_renders_scripts(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.put("/admin/resources/locations/2")
        .acting_as(&admin)
        .json(json!({ "pickup_instructions": { "en": "Door 1 <script>alert(1)</script>", "fr": "" } }))
        .await
        .assert_redirect();

    assert_eq!(stored(2).await?, json!({ "en": "Door 1 <script>alert(1)</script>" }));
    let shown =
        page_at(&app, &admin, "/admin/resources/locations/2").await["props"]["record"]["values"]["pickup_instructions"]
            .clone();
    assert!(
        !shown["en"].as_str().unwrap_or_default().contains("<script>"),
        "{shown}"
    );
    assert_eq!(shown["fr"], json!(""));
    Ok(())
}

#[laravel::test]
async fn an_update_without_the_field_keeps_its_translations(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.put("/admin/resources/locations/1")
        .acting_as(&admin)
        .json(json!({ "phone": "+1 312 555 0199" }))
        .await
        .assert_redirect();

    assert_eq!(stored(1).await?, json!({ "en": ENGLISH, "fr": FRENCH }));
    Ok(())
}

#[laravel::test]
async fn translations_are_validated(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let cases = [
        (
            json!("Door 5E"),
            "The pickup instructions field must be a set of translations.",
        ),
        (
            json!({ "en": 5 }),
            "The pickup instructions field must be a set of translations.",
        ),
        (
            json!({ "de": "Tür 5E" }),
            "The pickup instructions field has no de translation.",
        ),
        (
            json!({ "en": "Door", "fr": "x".repeat(501) }),
            "The pickup instructions (fr) field must not be longer than 500 characters.",
        ),
    ];

    for (value, message) in cases {
        assert_eq!(refused(&app, &admin, value).await, json!([message]));
    }
    assert_eq!(stored(2).await?, json!({}));
    Ok(())
}

#[laravel::test(app = required_app)]
async fn a_required_translation_needs_the_default_language(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let errors = refused(&app, &admin, json!({ "en": "", "fr": "Porte 2" })).await;

    assert_eq!(errors, json!(["The pickup instructions field is required."]));
    Ok(())
}

#[laravel::test(app = listed_app)]
async fn the_list_shows_the_translation_with_fallback(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    app.put("/admin/resources/locations/2")
        .acting_as(&admin)
        .json(json!({ "pickup_instructions": { "fr": "Porte 2" } }))
        .await
        .assert_redirect();

    let page = page_at(&app, &admin, "/admin/resources/locations").await;

    let shown = |id: u64| {
        page["props"]["rows"]
            .as_array()
            .expect("rows")
            .iter()
            .find(|row| row["id"] == id)
            .map(|row| row["values"]["pickup_instructions"].clone())
            .expect("a row")
    };
    assert_eq!(shown(1), json!(ENGLISH));
    assert_eq!(shown(2), json!("Porte 2"));
    assert_eq!(shown(3), Value::Null);
    Ok(())
}

#[laravel::test(app = mcp_app)]
async fn translatable_fields_in_tool_schemas(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let owner = user("admin@fleet.test").await?;
    let token = panel::issue_token(&owner.id.to_string(), Some("0"), "Test").await?;

    let response = app
        .post("/admin/mcp")
        .header("authorization", format!("Bearer {token}"))
        .json(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {} }))
        .await;
    let listed: Value = serde_json::from_str(&response.text()).expect("a JSON-RPC answer");
    let update = listed["result"]["tools"]
        .as_array()
        .expect("a tool list")
        .iter()
        .find(|tool| tool["name"] == "locations_update")
        .cloned()
        .expect("locations_update");

    let language = json!({ "description": "Pickup instructions", "type": "string", "maxLength": 500 });
    assert_eq!(
        update["inputSchema"]["properties"]["pickup_instructions"],
        json!({
            "description": "Pickup instructions",
            "type": "object",
            "properties": { "en": language, "fr": language },
            "additionalProperties": false,
        })
    );
    Ok(())
}

#[test]
fn a_translatable_field_needs_locales() {
    let error = panel::Erased::<PickupLocations<NO_LOCALES>>::default()
        .validate()
        .unwrap_err();

    assert_eq!(
        error,
        r#"panel: translatable field "pickup_instructions" on "locations" has no locales"#
    );
}

#[test]
fn a_translatable_field_cant_be_searchable() {
    let error = panel::Erased::<PickupLocations<SEARCHABLE>>::default()
        .validate()
        .unwrap_err();

    assert_eq!(
        error,
        r#"panel: translatable field "pickup_instructions" on "locations" can't be searchable"#
    );
}

#[laravel::test]
async fn exports_write_translations_as_json(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let response = app.get("/admin/resources/locations/export/csv").acting_as(&admin).await;
    let (headers, rows) = panel::spreadsheet::simple_excel()
        .read("csv", &response.text().into_bytes())
        .expect("the export reads back");

    let column = headers
        .iter()
        .position(|header| header == "pickup_instructions")
        .expect("the column");
    let first = rows
        .iter()
        .find(|row| matches!(&row[0], Cell::Integer(1)) || matches!(&row[0], Cell::Text(id) if id == "1"))
        .expect("location 1");
    let Cell::Text(cell) = &first[column] else {
        panic!("cell = {:?}", first[column]);
    };
    assert_eq!(
        serde_json::from_str::<Value>(cell)?,
        json!({ "en": ENGLISH, "fr": FRENCH })
    );
    Ok(())
}

#[laravel::test]
async fn imports_read_translations_from_json(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let headers = ["id".to_owned(), "pickup_instructions".to_owned()];
    let rows = [
        vec![Cell::Integer(1), Cell::Text(String::new())],
        vec![Cell::Integer(2), Cell::Text(r#"{"fr": "Porte 2"}"#.to_owned())],
    ];
    let content = panel::spreadsheet::simple_excel()
        .write("csv", &headers, &rows)
        .expect("a csv file");

    let response = app
        .post("/admin/resources/locations/import")
        .acting_as(&admin)
        .attach("file", Attachment::from_data(content, "locations.csv"))
        .await;

    assert_eq!(response.status(), 302, "{}", response.text());
    assert_eq!(stored(2).await?, json!({ "fr": "Porte 2" }));
    assert_eq!(stored(1).await?, json!({ "en": ENGLISH, "fr": FRENCH }));
    Ok(())
}
