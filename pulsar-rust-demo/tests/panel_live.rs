use laravel::auth::Access;
use laravel::broadcast;
use laravel::db::Builder;
use laravel::model::update;
use laravel::testing::prelude::*;
use panel::{Field, Resource};
use serde_json::{Value, json};

use app::admin::VehiclesResource;
use app::models::{Location, User, Vehicle};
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

struct ParkedVehicles;

impl Resource for ParkedVehicles {
    type Model = Vehicle;
    type User = User;

    const KEY: &'static str = "parked-vehicles";
    const LABEL: &'static str = "Parked vehicles";
    const NAME: &'static str = "Parked vehicle";
    const LIVE: bool = false;

    fn fields() -> Vec<Field<Vehicle, User>> {
        VehiclesResource::fields()
            .into_iter()
            .filter(|field| !["reservations", "unavailabilities", "activity"].contains(&field.attribute))
            .collect()
    }

    fn query() -> Builder<Vehicle> {
        VehiclesResource::query()
    }

    fn record_id(vehicle: &Vehicle) -> u64 {
        vehicle.id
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

fn live_app() -> Application {
    app::testing::configure().with_envs(REVERB).create()
}

fn app_with_live_off() -> Application {
    app::testing::configure_with(app::panel().dashboard(app::admin::fleet()).live(false))
        .with_envs(REVERB)
        .create()
}

fn app_with_admin_live_false() -> Application {
    app::testing::configure()
        .with_envs(REVERB)
        .with_env("ADMIN_LIVE", "false")
        .create()
}

fn app_with_a_static_resource() -> Application {
    app::testing::configure_with(app::panel().dashboard(app::admin::fleet()).resource::<ParkedVehicles>())
        .with_envs(REVERB)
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
    assert_eq!(response.status(), 200, "{path} is not OK");

    serde_json::from_str(&response.text()).expect("a page object")
}

fn assert_live_on(page: &Value, prop: &str, channel: &str) {
    assert_eq!(
        page["liveProps"][prop],
        json!({ "listeners": [{ "channel": { "name": channel, "type": "private" }, "events": ["panel.changed"] }] }),
        "liveProps[{prop}] in {}",
        page["liveProps"]
    );
}

fn live_count(page: &Value) -> usize {
    page["liveProps"].as_object().map_or(0, serde_json::Map::len)
}

async fn seeded_admin(app: &Application) -> laravel::Result<User> {
    app.seed(seeders::fleet).await;
    user("admin@fleet.test").await
}

#[laravel::test(app = live_app)]
async fn index_props_are_live(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    let admin = seeded_admin(&app).await?;

    let page = page_at(&app, &admin, "/admin/resources/vehicles").await;

    assert_live_on(&page, "rows", "panel.vehicles");
    assert_live_on(&page, "pagination", "panel.vehicles");
    assert_eq!(live_count(&page), 2);
    Ok(())
}

#[laravel::test(app = live_app)]
async fn lens_props_are_live(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    let admin = seeded_admin(&app).await?;

    let page = page_at(&app, &admin, "/admin/resources/reservations/lenses/overdue").await;

    assert_live_on(&page, "rows", "panel.reservations");
    assert_live_on(&page, "pagination", "panel.reservations");
    Ok(())
}

#[laravel::test(app = live_app)]
async fn detail_record_and_relations_are_live(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    let admin = seeded_admin(&app).await?;

    let page = page_at(&app, &admin, "/admin/resources/vehicles/1").await;

    assert_live_on(&page, "record", "panel.vehicles");
    assert_live_on(&page, "relations.unavailabilities", "panel.unavailabilities");
    Ok(())
}

#[laravel::test(app = live_app)]
async fn dashboard_metrics_are_live_on_the_panel_channel(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    let admin = seeded_admin(&app).await?;

    let page = page_at(&app, &admin, "/admin").await;

    assert_live_on(&page, "metrics", "panel");
    Ok(())
}

#[laravel::test(app = live_app)]
async fn shared_live_config(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    let admin = seeded_admin(&app).await?;

    let page = page_at(&app, &admin, "/admin/resources/vehicles").await;

    assert_eq!(
        page["props"]["panel"]["live"],
        json!({ "key": "pulsar-key", "host": "localhost", "port": 8080, "scheme": "http", "auth_endpoint": "/admin/broadcasting/auth" })
    );
    Ok(())
}

#[laravel::test]
async fn no_live_props_without_reverb(app: Application) -> laravel::Result<()> {
    let admin = seeded_admin(&app).await?;

    let page = page_at(&app, &admin, "/admin/resources/vehicles").await;

    assert_eq!(live_count(&page), 0);
    assert_eq!(page["props"]["panel"]["live"], Value::Null);
    Ok(())
}

#[laravel::test(app = app_with_live_off)]
async fn live_false_on_the_panel_turns_it_off(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    let admin = seeded_admin(&app).await?;

    let page = page_at(&app, &admin, "/admin/resources/vehicles").await;

    assert_eq!(live_count(&page), 0);
    assert_eq!(page["props"]["panel"]["live"], Value::Null);
    Ok(())
}

#[laravel::test(app = app_with_admin_live_false)]
async fn admin_live_env_false_turns_it_off(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let admin = seeded_admin(&app).await?;

    let page = page_at(&app, &admin, "/admin/resources/vehicles").await;

    assert_eq!(live_count(&page), 0);
    assert_eq!(page["props"]["panel"]["live"], Value::Null);
    assert!(broadcasts.broadcast_named("panel.changed").is_empty());
    Ok(())
}

#[laravel::test(app = app_with_a_static_resource)]
async fn live_false_on_a_resource_turns_it_off(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    let admin = seeded_admin(&app).await?;

    assert_eq!(
        live_count(&page_at(&app, &admin, "/admin/resources/parked-vehicles").await),
        0
    );
    assert_live_on(
        &page_at(&app, &admin, "/admin/resources/drivers").await,
        "rows",
        "panel.drivers",
    );
    Ok(())
}

async fn rename_location() -> laravel::Result<()> {
    let mut location = Location::find(1_u64).await?.expect("the seeded depot");
    update!(location {
        name: "Renamed Depot".to_owned()
    })
    .await?;

    Ok(())
}

#[laravel::test(app = live_app)]
async fn saving_a_record_broadcasts_a_change(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    app.seed(seeders::fleet).await;
    let before = broadcasts.broadcast_named("panel.changed").len();

    rename_location().await?;

    let changed = &broadcasts.broadcast_named("panel.changed")[before..];
    let channels: Vec<&str> = changed
        .iter()
        .flat_map(|sent| sent.channels.iter().map(String::as_str))
        .collect();
    assert!(changed.iter().all(|sent| sent.payload == json!({})));
    assert!(channels.contains(&"private-panel.locations"), "{channels:?}");
    assert!(channels.contains(&"private-panel"), "{channels:?}");
    Ok(())
}

#[laravel::test]
async fn no_broadcasts_without_reverb(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    app.seed(seeders::fleet).await;

    rename_location().await?;

    assert!(broadcasts.broadcast_named("panel.changed").is_empty());
    Ok(())
}

async fn authorize_channel(app: &Application, user: Option<&User>, channel: &str) -> laravel::testing::TestResponse {
    let request = app
        .post("/admin/broadcasting/auth")
        .form([("socket_id", "1234.5678"), ("channel_name", channel)]);
    match user {
        Some(user) => request.acting_as(user).await,
        None => request.await,
    }
}

#[laravel::test(app = live_app)]
async fn channel_auth_allows_viewers(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    app.seed(seeders::fleet).await;
    let coordinator = user("coordinator@acme.test").await?;

    for channel in ["private-panel", "private-panel.vehicles"] {
        let response = authorize_channel(&app, Some(&coordinator), channel).await;
        assert_eq!(response.status(), 200, "{channel}");
        assert!(response.text().contains("pulsar-key:"), "{channel}");
    }
    Ok(())
}

#[laravel::test(app = live_app)]
async fn channel_auth_refuses_users_without_view_any(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    app.seed(seeders::fleet).await;
    let robert = user("robert@acme.test").await?;
    let roles = app
        .get("/admin/resources/roles")
        .acting_as(&robert)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;
    assert_eq!(roles.status(), 403);

    for channel in ["private-panel.roles", "private-panel.missing", "private-elsewhere"] {
        assert_eq!(
            authorize_channel(&app, Some(&robert), channel).await.status(),
            403,
            "{channel}"
        );
    }
    Ok(())
}

#[laravel::test(app = live_app)]
async fn channel_auth_needs_a_signed_in_user(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();

    let response = authorize_channel(&app, None, "private-panel").await;

    assert!(!response.text().contains("pulsar-key:"));
    Ok(())
}
