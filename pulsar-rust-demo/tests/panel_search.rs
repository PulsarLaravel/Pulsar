use laravel::auth::Access;
use laravel::db::Builder;
use laravel::testing::prelude::*;
use panel::{Field, Resource};
use serde_json::Value;

use app::admin::VehiclesResource;
use app::models::{User, Vehicle};
use app::seeders;

struct SearchVehicles<const HIDDEN: bool, const DENY: bool>;

impl<const HIDDEN: bool, const DENY: bool> Resource for SearchVehicles<HIDDEN, DENY> {
    type Model = Vehicle;
    type User = User;

    const KEY: &'static str = "vehicles";
    const LABEL: &'static str = "Vehicles";
    const NAME: &'static str = "Vehicle";
    const GLOBALLY_SEARCHABLE: bool = !HIDDEN;

    fn fields() -> Vec<Field<Vehicle, User>> {
        VehiclesResource::fields()
    }

    fn filters() -> Vec<panel::Filter<Vehicle, User>> {
        VehiclesResource::filters()
    }

    fn actions() -> Vec<panel::Action<Vehicle, User>> {
        VehiclesResource::actions()
    }

    fn lenses() -> Vec<panel::Lens<Vehicle, User>> {
        VehiclesResource::lenses()
    }

    fn query() -> Builder<Vehicle> {
        VehiclesResource::query()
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
        if DENY && (vehicle.id == 9 || vehicle.id == 8) {
            return Ok(Access::deny("hidden"));
        }

        VehiclesResource::view(user, vehicle).await
    }
}

fn panel_with<const HIDDEN: bool, const DENY: bool>() -> Application {
    let panel = panel::PanelServiceProvider::new()
        .name("Fleet Rust")
        .replacing_inertia::<app::http::middleware::HandleInertiaRequests>()
        .resource::<SearchVehicles<HIDDEN, DENY>>()
        .resource::<app::admin::CompaniesResource>()
        .resource::<app::admin::DriversResource>()
        .resource::<app::admin::LocationsResource>()
        .resource::<app::admin::ReservationsResource>()
        .resource::<app::admin::UnavailabilitiesResource>()
        .resource::<app::admin::UsersResource>()
        .activity::<app::admin::FleetActivity>()
        .tool::<app::admin::FindAvailableVehicles>()
        .permissions::<app::admin::FleetPermissions>()
        .teams(app::admin::teams)
        .gate(|_user: &User| panel::team_id().is_some());

    app::testing::configure_with(panel).create()
}

fn app_with_search() -> Application {
    app::testing::configure_with(app::panel()).create()
}

fn app_denying_two_vehicles() -> Application {
    panel_with::<false, true>()
}

fn app_without_vehicle_search() -> Application {
    panel_with::<true, false>()
}

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

async fn search(app: &Application, user: &User, query: &str) -> Vec<Value> {
    let response = app.get(format!("/admin/search?q={query}")).acting_as(user).await;
    assert_eq!(response.status(), 200, "{}", response.text());
    let answer: Value = response.json();

    answer["groups"].as_array().cloned().unwrap_or_default()
}

fn keys(groups: &[Value]) -> Vec<String> {
    groups
        .iter()
        .map(|group| group["resource"]["key"].as_str().unwrap_or_default().to_owned())
        .collect()
}

fn ids(groups: &[Value], key: &str) -> Vec<u64> {
    groups
        .iter()
        .find(|group| group["resource"]["key"] == key)
        .and_then(|group| group["results"].as_array())
        .map(|results| results.iter().filter_map(|result| result["id"].as_u64()).collect())
        .unwrap_or_default()
}

async fn listed(app: &Application, user: &User, path: &str) -> Vec<u64> {
    let response = app
        .get(path)
        .acting_as(user)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;
    let page: Value = serde_json::from_str(&response.text()).expect("a page");

    page["props"]["rows"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| row["id"].as_u64())
        .collect()
}

#[laravel::test(app = app_with_search)]
async fn global_search_reads_the_first_of_a_repeated_query(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let response = app.get("/admin/search?q=FLT-000&q=zzz").acting_as(&admin).await;

    assert_eq!(response.status(), 200, "{}", response.text());
    let answer: Value = response.json();
    assert_eq!(answer["query"], "FLT-000");
    assert_eq!(keys(answer["groups"].as_array().expect("groups")), ["vehicles"]);
    Ok(())
}

#[laravel::test(app = app_with_search)]
async fn global_search_groups_up_to_five_results_per_resource(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let groups = search(&app, &admin, "FLT-000").await;

    let expected = listed(&app, &admin, "/admin/resources/vehicles?search=FLT-000").await;
    assert_eq!(keys(&groups), ["vehicles"]);
    assert_eq!(ids(&groups, "vehicles"), expected[..5]);
    assert_eq!(groups[0]["resource"]["label"], "Vehicles");
    assert_eq!(groups[0]["results"][0]["href"], "/admin/resources/vehicles/9");
    assert!(
        groups[0]["results"][0]["title"]
            .as_str()
            .is_some_and(|title| !title.is_empty())
    );
    Ok(())
}

#[laravel::test(app = app_with_search)]
async fn global_search_spans_resources_in_navigation_order(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let keys = keys(&search(&app, &admin, "acme").await);

    let companies = keys.iter().position(|key| key == "companies").expect("companies");
    let locations = keys.iter().position(|key| key == "locations").expect("locations");
    assert!(companies < locations, "{keys:?}");
    Ok(())
}

#[laravel::test(app = app_with_search)]
async fn global_search_keeps_to_the_scope(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = user("coordinator@acme.test").await?;

    let groups = search(&app, &coordinator, "FLT").await;

    let expected = listed(&app, &coordinator, "/admin/resources/vehicles?search=FLT").await;
    assert_eq!(ids(&groups, "vehicles"), expected[..expected.len().min(5)]);
    Ok(())
}

#[laravel::test(app = app_denying_two_vehicles)]
async fn global_search_leaves_out_records_the_view_policy_refuses(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    assert_eq!(ids(&search(&app, &admin, "FLT-000").await, "vehicles"), [7, 6, 5, 4, 3]);
    Ok(())
}

#[laravel::test(app = app_without_vehicle_search)]
async fn global_search_can_be_turned_off_per_resource(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    assert!(!keys(&search(&app, &admin, "FLT").await).contains(&"vehicles".to_owned()));
    Ok(())
}

#[laravel::test(app = app_with_search)]
async fn global_search_needs_two_characters_and_treats_wildcards_literally(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    assert!(search(&app, &admin, "F").await.is_empty());
    assert!(search(&app, &admin, "%25%25").await.is_empty());
    Ok(())
}
