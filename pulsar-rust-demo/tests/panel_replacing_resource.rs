use laravel::auth::Access;
use laravel::db::Builder;
use laravel::testing::prelude::*;
use panel::{Action, Field, Filter, Lens, Order, Resource};
use serde_json::json;
use spatie_activitylog::Activity;
use spatie_permission::{Registrar, TeamRole};

use app::admin::VehiclesResource;
use app::models::{User, Vehicle};
use app::seeders;

struct WashableVehicles;

impl Resource for WashableVehicles {
    type Model = Vehicle;
    type User = User;

    const KEY: &'static str = VehiclesResource::KEY;
    const LABEL: &'static str = VehiclesResource::LABEL;
    const NAME: &'static str = VehiclesResource::NAME;
    const GLOBALLY_SEARCHABLE: bool = VehiclesResource::GLOBALLY_SEARCHABLE;
    const GROUP: Option<&'static str> = VehiclesResource::GROUP;
    const ICON: Option<&'static str> = VehiclesResource::ICON;
    const ADMIN: bool = VehiclesResource::ADMIN;
    const LIVE: bool = VehiclesResource::LIVE;

    fn fields() -> Vec<Field<Vehicle, User>> {
        VehiclesResource::fields()
    }

    fn query() -> Builder<Vehicle> {
        VehiclesResource::query()
    }

    fn actions() -> Vec<Action<Vehicle, User>> {
        let mut actions = VehiclesResource::actions();
        actions.push(Action::new(
            "wash",
            "Wash",
            |_user: User, _vehicle: Vehicle, _input| async { Ok(()) },
        ));

        actions
    }

    fn filters() -> Vec<Filter<Vehicle, User>> {
        VehiclesResource::filters()
    }

    fn lenses() -> Vec<Lens<Vehicle, User>> {
        VehiclesResource::lenses()
    }

    fn order_by() -> Vec<Order<Vehicle>> {
        VehiclesResource::order_by()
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

    async fn defaults(user: &User, values: laravel::db::Values) -> laravel::Result<laravel::db::Values> {
        VehiclesResource::defaults(user, values).await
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

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

fn app_with_washable_vehicles() -> Application {
    app::testing::configure_with(app::panel().replacing_resource::<WashableVehicles>()).create()
}

#[test]
fn a_replacement_after_permissions_names_its_new_action() {
    let names = app::panel().replacing_resource::<WashableVehicles>().permission_names();

    assert!(names.contains(&"run wash on vehicles".to_owned()), "{names:?}");
}

#[laravel::test(app = app_with_washable_vehicles)]
async fn a_replacement_after_permissions_runs_its_new_action_for_a_role_granted_it(
    app: Application,
) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let viewer = user("robert@acme.test").await?;
    app.get("/admin/resources/vehicles")
        .acting_as(&viewer)
        .await
        .assert_ok();
    let registrar = laravel::resolve::<Registrar<TeamRole>>().await?;
    let role = registrar.create_role("washer", "web", Some("1")).await?;
    registrar
        .role(&role)
        .await?
        .sync_permissions(["view vehicles", "run wash on vehicles"])
        .await?;
    registrar
        .for_model(&viewer)?
        .for_team("1")?
        .assign_role("washer")
        .await?;

    app.post("/admin/resources/vehicles/actions/wash")
        .acting_as(&viewer)
        .from("/admin/resources/vehicles")
        .json(json!({ "ids": [1] }))
        .await
        .assert_redirect();

    let runs: Vec<String> = Activity::query()
        .filter(Activity::event.eq("run"))
        .get()
        .await?
        .into_iter()
        .map(|row| row.description)
        .collect();
    assert_eq!(runs, ["Ran Wash"], "the log names the action by its label");
    Ok(())
}

struct Missing;

impl Resource for Missing {
    type Model = Vehicle;
    type User = User;

    const KEY: &'static str = "missing";
    const LABEL: &'static str = "Missing";
    const NAME: &'static str = "missing";

    fn fields() -> Vec<Field<Vehicle, User>> {
        VehiclesResource::fields()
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

    async fn view_any(_user: &User) -> laravel::Result<Access> {
        Ok(Access::allow())
    }

    async fn create(_user: &User) -> laravel::Result<Access> {
        Ok(Access::allow())
    }

    async fn update(_user: &User, _vehicle: &Vehicle) -> laravel::Result<Access> {
        Ok(Access::allow())
    }

    async fn delete(_user: &User, _vehicle: &Vehicle) -> laravel::Result<Access> {
        Ok(Access::allow())
    }

    async fn view(_user: &User, _vehicle: &Vehicle) -> laravel::Result<Access> {
        Ok(Access::allow())
    }
}

fn app_replacing_a_missing_resource() -> Application {
    app::testing::configure_with(app::panel().replacing_resource::<Missing>()).create()
}

#[laravel::test(app = app_replacing_a_missing_resource)]
#[should_panic(expected = "replacing_resource found no resource with the key")]
async fn replacing_a_resource_no_one_registered_fails_at_boot(_app: Application) {}
