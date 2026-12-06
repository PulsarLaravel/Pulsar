use laravel::auth::Access;
use laravel::db::Builder;
use laravel::testing::prelude::*;
use panel::{ErasedResource, Field, Resource};
use serde_json::{Value, json};
use spatie_permission::{Registrar, TeamRole};

use app::admin::{DriversResource, VehiclesResource};
use app::models::{Reservation, User, Vehicle};
use app::seeders;

const VEHICLE_ONE_TITLE: &str = "2026 Mercedes-Benz S-Class · FLT-0001";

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

async fn breadcrumbs_at(app: &Application, user: &User, path: &str) -> Value {
    page_at(app, user, path).await["props"]["breadcrumbs"].clone()
}

fn linked(label: &str, href: &str) -> Value {
    json!({ "label": label, "href": href })
}

fn current(label: &str) -> Value {
    json!({ "label": label, "href": null })
}

async fn grant_acme_role(email: &str, name: &str, permissions: &[&str]) -> laravel::Result<()> {
    let registrar = laravel::resolve::<Registrar<TeamRole>>().await?;
    let role = registrar.create_role(name, "web", Some("1")).await?;
    registrar
        .role(&role)
        .await?
        .sync_permissions(permissions.iter().copied())
        .await?;

    registrar
        .for_model(&user(email).await?)?
        .for_team("1")?
        .assign_role(name)
        .await
}

#[laravel::test]
async fn vehicle_detail_breadcrumbs(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let trail = breadcrumbs_at(&app, &admin, "/admin/resources/vehicles/1").await;

    assert_eq!(
        trail,
        json!([
            linked("Companies", "/admin/resources/companies"),
            linked("Acme Holdings", "/admin/resources/companies/1"),
            linked("Acme O'Hare Garage", "/admin/resources/locations/1"),
            current(VEHICLE_ONE_TITLE),
        ])
    );
    Ok(())
}

#[laravel::test]
async fn edit_breadcrumbs_end_with_edit(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let trail = breadcrumbs_at(&app, &admin, "/admin/resources/vehicles/1/edit").await;

    assert_eq!(
        trail,
        json!([
            linked("Companies", "/admin/resources/companies"),
            linked("Acme Holdings", "/admin/resources/companies/1"),
            linked("Acme O'Hare Garage", "/admin/resources/locations/1"),
            linked(VEHICLE_ONE_TITLE, "/admin/resources/vehicles/1"),
            current("Edit"),
        ])
    );
    Ok(())
}

#[laravel::test]
async fn create_via_breadcrumbs(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let via = breadcrumbs_at(&app, &admin, "/admin/resources/vehicles/new?via=locations&via_id=1").await;
    let plain = breadcrumbs_at(&app, &admin, "/admin/resources/vehicles/new").await;

    assert_eq!(
        via,
        json!([
            linked("Companies", "/admin/resources/companies"),
            linked("Acme Holdings", "/admin/resources/companies/1"),
            linked("Acme O'Hare Garage", "/admin/resources/locations/1"),
            current("New vehicle"),
        ])
    );
    assert_eq!(
        plain,
        json!([linked("Vehicles", "/admin/resources/vehicles"), current("New vehicle")])
    );
    Ok(())
}

#[laravel::test]
async fn index_and_lens_breadcrumbs(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let index = breadcrumbs_at(&app, &admin, "/admin/resources/vehicles").await;
    let lens = breadcrumbs_at(&app, &admin, "/admin/resources/reservations/lenses/overdue").await;

    assert_eq!(index, json!([current("Vehicles")]));
    assert_eq!(
        lens,
        json!([
            linked("Reservations", "/admin/resources/reservations"),
            current("Overdue returns")
        ])
    );
    Ok(())
}

#[laravel::test]
async fn trail_stops_at_hidden_ancestor(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    grant_acme_role(
        "leslie@acme.test",
        "vehicle-viewer",
        &["view reservations", "view vehicles", "view locations"],
    )
    .await?;
    let leslie = user("leslie@acme.test").await?;

    let page = page_at(&app, &leslie, "/admin/resources/reservations/1").await;

    assert_eq!(
        page["props"]["breadcrumbs"],
        json!([
            linked("Locations", "/admin/resources/locations"),
            linked("Acme O'Hare Garage", "/admin/resources/locations/1"),
            linked(VEHICLE_ONE_TITLE, "/admin/resources/vehicles/1"),
            current("Reservation #1"),
        ])
    );
    for (name, value) in page["props"].as_object().expect("props") {
        assert!(
            name == "team" || !value.to_string().contains("Acme Holdings"),
            "prop {name} names the company the user cannot view: {value}"
        );
    }
    Ok(())
}

#[laravel::test]
async fn trail_stops_at_null_parent(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let trail = breadcrumbs_at(&app, &admin, "/admin/resources/users/1").await;

    assert_eq!(
        trail,
        json!([linked("Users", "/admin/resources/users"), current("Ada Admin")])
    );
    Ok(())
}

struct TwiceParented;

impl Resource for TwiceParented {
    type Model = Reservation;
    type User = User;

    const KEY: &'static str = "twice-parented";
    const LABEL: &'static str = "Twice parented";
    const NAME: &'static str = "Twice parented";

    fn fields() -> Vec<Field<Reservation, User>> {
        vec![
            Field::belongs_to::<VehiclesResource>("Vehicle", Reservation::vehicle_id).parent(),
            Field::belongs_to::<DriversResource>("Driver", Reservation::driver_id).parent(),
        ]
    }

    fn query() -> Builder<Reservation> {
        Reservation::query()
    }

    fn record_id(reservation: &Reservation) -> u64 {
        reservation.id
    }

    async fn view_any(_user: &User) -> laravel::Result<Access> {
        Ok(Access::allow())
    }

    async fn create(_user: &User) -> laravel::Result<Access> {
        Ok(Access::allow())
    }

    async fn view(_user: &User, _reservation: &Reservation) -> laravel::Result<Access> {
        Ok(Access::allow())
    }

    async fn update(_user: &User, _reservation: &Reservation) -> laravel::Result<Access> {
        Ok(Access::allow())
    }

    async fn delete(_user: &User, _reservation: &Reservation) -> laravel::Result<Access> {
        Ok(Access::allow())
    }
}

#[test]
fn two_parent_fields_fail_boot() {
    let error = panel::Erased::<TwiceParented>::default().validate().unwrap_err();

    assert_eq!(
        error,
        r#"panel: "twice-parented" has two parent fields, "vehicle_id" and "driver_id""#
    );
}

#[test]
#[should_panic(expected = r#"panel: parent() needs a BelongsTo field, and "make" is text"#)]
fn parent_on_another_field_panics() {
    let _ = Field::<Vehicle, User>::text("Make", Vehicle::make).parent();
}

#[test]
#[should_panic(expected = r#"panel: collapsed() needs a HasMany or MorphMany field, and "make" is text"#)]
fn collapsed_on_another_field_panics() {
    let _ = Field::<Vehicle, User>::text("Make", Vehicle::make).collapsed();
}

#[test]
#[should_panic(expected = r#"panel: tab() needs a HasMany or MorphMany field, and "make" is text"#)]
fn tab_on_another_field_panics() {
    let _ = Field::<Vehicle, User>::text("Make", Vehicle::make).tab("Bookings");
}

fn live_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("BROADCAST_CONNECTION", "reverb"),
            ("REVERB_APP_ID", "pulsar"),
            ("REVERB_APP_KEY", "pulsar-key"),
            ("REVERB_APP_SECRET", "pulsar-secret"),
            ("REVERB_HOST", "localhost"),
            ("REVERB_PORT", "8080"),
            ("REVERB_SCHEME", "http"),
        ])
        .create()
}

#[laravel::test(app = live_app)]
async fn detail_breadcrumbs_name_the_record_with_live_on(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let trail = breadcrumbs_at(&app, &admin, "/admin/resources/users/1").await;

    assert_eq!(
        trail,
        json!([linked("Users", "/admin/resources/users"), current("Ada Admin")])
    );
    Ok(())
}
