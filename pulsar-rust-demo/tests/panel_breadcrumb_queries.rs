use std::sync::atomic::{AtomicUsize, Ordering};

use laravel::auth::Access;
use laravel::db::{Builder, Values};
use laravel::testing::prelude::*;
use panel::{Field, Resource};

use app::admin::{
    CompaniesResource, DriversResource, FindAvailableVehicles, FleetActivity, FleetPermissions, LocationsResource,
    ReservationsResource, UnavailabilitiesResource, UsersResource, VehiclesResource, fleet, teams,
};
use app::models::{Company, Location, User};
use app::seeders;

static LOCATION_LOADS: AtomicUsize = AtomicUsize::new(0);

struct CountedLocations;

impl Resource for CountedLocations {
    type Model = Location;
    type User = User;

    const KEY: &'static str = LocationsResource::KEY;
    const LABEL: &'static str = LocationsResource::LABEL;
    const GROUP: Option<&'static str> = LocationsResource::GROUP;
    const ICON: Option<&'static str> = LocationsResource::ICON;
    const NAME: &'static str = LocationsResource::NAME;

    fn fields() -> Vec<Field<Location, User>> {
        LocationsResource::fields()
    }

    fn query() -> Builder<Location> {
        LocationsResource::query()
    }

    fn record_id(location: &Location) -> u64 {
        LocationsResource::record_id(location)
    }

    fn title(location: &Location) -> String {
        LocationsResource::title(location)
    }

    async fn scope(user: &User, query: Builder<Location>) -> laravel::Result<Builder<Location>> {
        LOCATION_LOADS.fetch_add(1, Ordering::SeqCst);
        LocationsResource::scope(user, query).await
    }

    async fn defaults(user: &User, values: Values) -> laravel::Result<Values> {
        LocationsResource::defaults(user, values).await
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

struct UntitledCompanies<const FAILING: bool>;

impl<const FAILING: bool> Resource for UntitledCompanies<FAILING> {
    type Model = Company;
    type User = User;

    const KEY: &'static str = CompaniesResource::KEY;
    const LABEL: &'static str = CompaniesResource::LABEL;
    const GROUP: Option<&'static str> = CompaniesResource::GROUP;
    const ICON: Option<&'static str> = CompaniesResource::ICON;
    const NAME: &'static str = CompaniesResource::NAME;

    fn fields() -> Vec<Field<Company, User>> {
        CompaniesResource::fields()
    }

    fn query() -> Builder<Company> {
        CompaniesResource::query()
    }

    fn record_id(company: &Company) -> u64 {
        CompaniesResource::record_id(company)
    }

    fn title(_company: &Company) -> String {
        String::new()
    }

    async fn scope(user: &User, query: Builder<Company>) -> laravel::Result<Builder<Company>> {
        if FAILING {
            return Err(laravel::Error::msg("the companies table is unreachable"));
        }

        CompaniesResource::scope(user, query).await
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

fn app_with<L: Resource<User = User, Model = Location>, C: Resource<User = User, Model = Company>>() -> Application {
    let provider = panel::PanelServiceProvider::new()
        .name("Fleet Rust")
        .replacing_inertia::<app::http::middleware::HandleInertiaRequests>()
        .resource::<VehiclesResource>()
        .resource::<C>()
        .resource::<DriversResource>()
        .resource::<L>()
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

fn app_counting_locations() -> Application {
    app_with::<CountedLocations, CompaniesResource>()
}

fn app_untitled_companies() -> Application {
    app_with::<LocationsResource, UntitledCompanies<false>>()
}

fn app_failing_companies() -> Application {
    app_with::<LocationsResource, UntitledCompanies<true>>()
}

async fn location_loads_on(app: &Application, path: &str) -> laravel::Result<usize> {
    let admin = User::query()
        .filter(User::email.eq("admin@fleet.test"))
        .first_or_fail()
        .await?;
    LOCATION_LOADS.store(0, Ordering::SeqCst);
    let response = app
        .get(path)
        .acting_as(&admin)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;
    assert_eq!(response.status(), 200, "{path} is not OK");

    Ok(LOCATION_LOADS.load(Ordering::SeqCst))
}

#[laravel::test(app = app_counting_locations)]
async fn breadcrumbs_load_each_ancestor_once(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;

    let loads = [
        location_loads_on(&app, "/admin/resources/locations/1").await?,
        location_loads_on(&app, "/admin/resources/locations/1/edit").await?,
        location_loads_on(&app, "/admin/resources/vehicles/1").await?,
    ];

    assert_eq!(loads, [1, 1, 1]);
    Ok(())
}

#[laravel::test(app = app_failing_companies)]
async fn an_ancestor_that_fails_to_load_fails_the_page(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = User::query()
        .filter(User::email.eq("admin@fleet.test"))
        .first_or_fail()
        .await?;

    let response = app
        .get("/admin/resources/vehicles/1")
        .acting_as(&admin)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;

    assert_eq!(response.status(), 500);
    Ok(())
}

#[laravel::test(app = app_untitled_companies)]
async fn an_untitled_ancestor_is_named_by_its_kind(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = User::query()
        .filter(User::email.eq("admin@fleet.test"))
        .first_or_fail()
        .await?;

    let response = app
        .get("/admin/resources/vehicles/1")
        .acting_as(&admin)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;
    let page: serde_json::Value = serde_json::from_str(&response.text()).expect("a page object");

    assert_eq!(
        page["props"]["breadcrumbs"][1],
        serde_json::json!({ "label": "Company #1", "href": "/admin/resources/companies/1" })
    );
    Ok(())
}
