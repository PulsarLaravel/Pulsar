use laravel::auth::Access;
use laravel::db::Builder;
use laravel::testing::prelude::*;
use panel::{Field, Resource};
use serde_json::{Value, json};

use app::admin::{
    CompaniesResource, DriversResource, FindAvailableVehicles, FleetActivity, FleetPermissions, LocationsResource,
    ReservationsResource, UnavailabilitiesResource, UsersResource, VehiclesResource, fleet, teams,
};
use app::models::{User, Vehicle};
use app::seeders;

const REVERB: [(&str, &str); 7] = [
    ("BROADCAST_CONNECTION", "reverb"),
    ("REVERB_APP_ID", "pulsar"),
    ("REVERB_APP_KEY", "pulsar-key"),
    ("REVERB_APP_SECRET", "pulsar-secret"),
    ("REVERB_HOST", "localhost"),
    ("REVERB_PORT", "8080"),
    ("REVERB_SCHEME", "http"),
];

const COMPANY_PAGE: &str = "/admin/resources/companies/1";

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

async fn vehicle_page(app: &Application) -> laravel::Result<Value> {
    let admin = user("admin@fleet.test").await?;
    let response = app
        .get("/admin/resources/vehicles/1")
        .acting_as(&admin)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;
    assert_eq!(response.status(), 200);

    Ok(serde_json::from_str(&response.text()).expect("a page object"))
}

async fn relation(app: &Application, name: &str) -> laravel::Result<Value> {
    let admin = user("admin@fleet.test").await?;
    let response = app
        .get("/admin/resources/vehicles/1")
        .acting_as(&admin)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .header("x-inertia-partial-data", format!("relations.{name}"))
        .header("x-inertia-partial-component", "Panel/ResourceDetail")
        .await;
    assert_eq!(response.status(), 200);
    let page: Value = serde_json::from_str(&response.text()).expect("a page object");

    Ok(page["props"]["relations"][name].clone())
}

fn deferred_list(page: &Value) -> Vec<String> {
    let mut deferred: Vec<String> = page["deferredProps"]
        .as_object()
        .into_iter()
        .flat_map(|groups| groups.values())
        .flat_map(|props| props.as_array().into_iter().flatten())
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    deferred.sort();

    deferred
}

fn descriptor_named(page: &Value, attribute: &str) -> Value {
    page["props"]["fields"]
        .as_array()
        .and_then(|fields| fields.iter().find(|field| field["attribute"] == attribute))
        .cloned()
        .unwrap_or_else(|| panic!("no field {attribute:?}"))
}

fn assert_live_on(page: &Value, prop: &str, channel: &str) {
    assert_eq!(
        page["liveProps"][prop],
        json!({ "listeners": [{ "channel": { "name": channel, "type": "private" }, "events": ["panel.changed"] }] }),
        "liveProps[{prop}] in {}",
        page["liveProps"]
    );
}

#[laravel::test]
async fn collapsed_relation_is_optional(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let page = vehicle_page(&app).await?;

    assert!(
        !deferred_list(&page).contains(&"relations.activity".to_owned()),
        "deferred = {:?}, want the collapsed activity card left out",
        deferred_list(&page)
    );
    assert!(
        page["props"]["relations"]["activity"].is_null(),
        "the collapsed activity card loaded on the first visit"
    );
    assert!(relation(&app, "activity").await?["rows"].is_array());
    Ok(())
}

#[laravel::test]
async fn tab_group_loads_only_the_tab_asked_for(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let page = vehicle_page(&app).await?;

    assert_eq!(deferred_list(&page), Vec::<String>::new());
    for attribute in ["reservations", "unavailabilities"] {
        assert!(
            page["props"]["relations"].get(attribute).is_none(),
            "{attribute} loaded on the first visit"
        );
        assert!(relation(&app, attribute).await?["rows"].is_array());
    }
    Ok(())
}

#[laravel::test]
async fn relation_descriptors_carry_collapsed_and_tab(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let page = vehicle_page(&app).await?;

    for (attribute, collapsed, tab) in [
        ("reservations", false, json!("Bookings")),
        ("unavailabilities", false, json!("Bookings")),
        ("activity", true, Value::Null),
    ] {
        let descriptor = descriptor_named(&page, attribute);
        assert_eq!(descriptor["collapsed"], json!(collapsed), "{descriptor}");
        assert_eq!(descriptor["tab"], tab, "{descriptor}");
    }
    Ok(())
}

struct CollapsedBookings;

impl Resource for CollapsedBookings {
    type Model = Vehicle;
    type User = User;

    const KEY: &'static str = VehiclesResource::KEY;
    const LABEL: &'static str = VehiclesResource::LABEL;
    const NAME: &'static str = VehiclesResource::NAME;

    fn fields() -> Vec<Field<Vehicle, User>> {
        VehiclesResource::fields()
            .into_iter()
            .map(|field| {
                if field.attribute == "reservations" {
                    return field.collapsed();
                }

                field
            })
            .collect()
    }

    fn query() -> Builder<Vehicle> {
        VehiclesResource::query()
    }

    fn actions() -> Vec<panel::Action<Vehicle, User>> {
        VehiclesResource::actions()
    }

    fn filters() -> Vec<panel::Filter<Vehicle, User>> {
        VehiclesResource::filters()
    }

    fn lenses() -> Vec<panel::Lens<Vehicle, User>> {
        VehiclesResource::lenses()
    }

    fn record_id(vehicle: &Vehicle) -> u64 {
        vehicle.id
    }

    fn title(vehicle: &Vehicle) -> String {
        VehiclesResource::title(vehicle)
    }

    async fn scope(user: &User, query: Builder<Vehicle>) -> laravel::Result<Builder<Vehicle>> {
        VehiclesResource::scope(user, query).await
    }

    async fn view_any(user: &User) -> laravel::Result<Access> {
        VehiclesResource::view_any(user).await
    }

    async fn create(user: &User) -> laravel::Result<Access> {
        VehiclesResource::create(user).await
    }

    async fn update(user: &User, vehicle: &Vehicle) -> laravel::Result<Access> {
        VehiclesResource::update(user, vehicle).await
    }

    async fn delete(user: &User, vehicle: &Vehicle) -> laravel::Result<Access> {
        VehiclesResource::delete(user, vehicle).await
    }

    async fn view(user: &User, vehicle: &Vehicle) -> laravel::Result<Access> {
        VehiclesResource::view(user, vehicle).await
    }
}

fn app_with_collapsed_bookings() -> Application {
    let provider = panel::PanelServiceProvider::new()
        .name("Fleet Rust")
        .replacing_inertia::<app::http::middleware::HandleInertiaRequests>()
        .resource::<CollapsedBookings>()
        .resource::<CompaniesResource>()
        .resource::<DriversResource>()
        .resource::<LocationsResource>()
        .resource::<ReservationsResource>()
        .resource::<UnavailabilitiesResource>()
        .resource::<UsersResource<FleetPermissions>>()
        .activity::<FleetActivity>()
        .tool::<FindAvailableVehicles>()
        .permissions::<FleetPermissions>()
        .markdown()
        .teams(teams)
        .gate(|_user: &User| panel::team_id().is_some())
        .dashboard(fleet());

    app::testing::configure_with(provider).create()
}

#[laravel::test(app = app_with_collapsed_bookings)]
async fn collapsed_tab_group_is_all_optional(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let page = vehicle_page(&app).await?;

    assert_eq!(deferred_list(&page), Vec::<String>::new());
    Ok(())
}

fn live_app() -> Application {
    app::testing::configure().with_envs(REVERB).create()
}

#[laravel::test(app = live_app)]
async fn optional_relations_stay_live(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let page = vehicle_page(&app).await?;

    assert_live_on(&page, "relations.unavailabilities", "panel.unavailabilities");
    assert_live_on(&page, "relations.activity", "panel.activity");
    Ok(())
}

async fn new_location(app: &Application, query: &str) -> laravel::Result<laravel::testing::TestResponse> {
    let admin = user("admin@fleet.test").await?;

    Ok(app
        .post(format!("/admin/resources/locations{query}"))
        .acting_as(&admin)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .header("referer", COMPANY_PAGE)
        .json(json!({
            "company_id": 1, "name": "Midway Garage", "address": "5700 S Cicero Ave", "city": "Chicago",
            "timezone": "America/Chicago", "phone": "+1 312 555 0199",
        }))
        .await)
}

fn encoded(target: &str) -> String {
    target
        .replace('%', "%25")
        .replace('/', "%2F")
        .replace(':', "%3A")
        .replace('?', "%3F")
        .replace('&', "%26")
        .replace('=', "%3D")
}

#[laravel::test]
async fn store_return_keeps_the_card_page_and_search(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let back = "/admin/resources/companies/1?locations_page=2&locations_search=hare";

    let response = new_location(&app, &format!("?return={}", encoded(back))).await?;

    assert_eq!(response.header("location"), Some(back), "status {}", response.status());
    Ok(())
}

#[laravel::test]
async fn store_redirects_to_return(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let response = new_location(&app, &format!("?return={}", encoded(COMPANY_PAGE))).await?;

    assert_eq!(
        response.header("location"),
        Some(COMPANY_PAGE),
        "status {}",
        response.status()
    );
    Ok(())
}

#[laravel::test]
async fn store_redirects_to_the_first_of_a_repeated_return(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let query = format!(
        "?return={}&return={}",
        encoded(COMPANY_PAGE),
        encoded("/admin/resources/companies/2")
    );

    let response = new_location(&app, &query).await?;

    assert_eq!(
        response.header("location"),
        Some(COMPANY_PAGE),
        "status {}",
        response.status()
    );
    Ok(())
}

#[laravel::test]
async fn store_ignores_foreign_return(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    for target in ["//evil.test", "https://evil.test", "/elsewhere", "/admin//x"] {
        let response = new_location(&app, &format!("?return={}", encoded(target))).await?;

        let location = response.header("location").unwrap_or_default().to_owned();
        assert!(
            location.starts_with("/admin/resources/locations/"),
            "{target}: redirect = {} {location:?}, want the new location",
            response.status()
        );
    }
    Ok(())
}

#[laravel::test]
async fn store_validation_failure_keeps_the_errors_on_the_parent_page(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let response = app
        .post(format!("/admin/resources/locations?return={}", encoded(COMPANY_PAGE)))
        .acting_as(&admin)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .header("referer", COMPANY_PAGE)
        .json(json!({ "company_id": 1 }))
        .await;

    assert_eq!(response.status(), 422);
    assert_eq!(response.header("location"), None);
    let body: Value = serde_json::from_str(&response.text()).expect("a JSON error body");
    assert!(body["errors"]["name"].is_array(), "{body}");
    Ok(())
}
