use laravel::foundation::ApplicationBuilder;
use laravel::{Application, inertia, model};

use panel::permission::Permissions;
use spatie_medialibrary::MediaLibrary;
use spatie_permission::{PermissionConfig, TeamRole};

use crate::admin::{
    CompaniesResource, DriversResource, FindAvailableVehicles, FleetActivity, FleetPermissions, LocationsResource,
    ReservationsResource, UnavailabilitiesResource, UsersResource, VehiclesResource, fleet, observe_fleet, teams,
};
use crate::http::middleware::{HandleInertiaRequests, example_middleware};
use crate::models::{Company, Driver, User, Vehicle};
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn panel() -> panel::PanelServiceProvider<User> {
    panel_with::<FleetPermissions>()
        .spreadsheets(panel::spreadsheet::simple_excel())
        .mcp()
        .ai_from_env(panel::ai::anthropic::from_env)
}

pub fn panel_with<C: Permissions<User = User>>() -> panel::PanelServiceProvider<User> {
    panel::PanelServiceProvider::new()
        .name("Fleet Rust")
        .replacing_inertia::<HandleInertiaRequests>()
        .resource::<VehiclesResource>()
        .resource::<CompaniesResource>()
        .resource::<DriversResource>()
        .resource::<LocationsResource>()
        .resource::<ReservationsResource>()
        .resource::<UnavailabilitiesResource>()
        .resource::<UsersResource<C>>()
        .activity::<FleetActivity>()
        .tool::<FindAvailableVehicles>()
        .permissions::<C>()
        .markdown()
        .teams(teams)
        .gate(|_user: &User| panel::team_id().is_some())
        .user(|user: &User| serde_json::json!({ "id": user.id, "name": user.name, "email": user.email }))
        .share(|_request| {
            Box::pin(async {
                let mut shared = serde_json::Map::new();
                shared.insert("support_email".to_owned(), serde_json::json!("help@fleet.test"));
                Ok(shared)
            })
        })
}

pub fn configure() -> ApplicationBuilder {
    configure_with(panel().dashboard(fleet()))
}

pub fn configure_with(panel: panel::PanelServiceProvider<User>) -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_config(|config, _| {
            config.section_mut::<PermissionConfig>().teams = true;
            config.section_mut::<spatie_translatable::Translatable>().fallback_any = true;
        })
        .with_providers(move |providers| {
            providers.add(spatie_permission::service_provider::<User, TeamRole>());
            providers.add(spatie_activitylog::service_provider());
            providers.add(spatie_tags::service_provider());
            providers.add(spatie_medialibrary::service_provider());
            providers.add(spatie_translatable::service_provider());
            providers.add(panel);
        })
        .with_events(|events, _| {
            observe_fleet(events);
            panel::tags::listen::<Vehicle>(events);
            panel::tags::listen::<Driver>(events);
            panel::media::listen::<Vehicle>(events);
            panel::media::listen::<Company>(events);
        })
        .with_services(|services| {
            services.singleton(async |app| Ok(media_library(app.config())));
        })
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
            auth.discover("panel");
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, _| {
            middleware.trust_proxies(["127.0.0.1/32", "::1/128"]);
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware);
            });
        })
}

pub fn media_library(config: &laravel::config::Config) -> MediaLibrary {
    let mut library = MediaLibrary::from_config(config);
    panel::media::private_disk(&mut library);
    panel::media::register::<VehiclesResource>(&mut library);
    panel::media::register::<CompaniesResource>(&mut library);
    panel::media::register::<ReservationsResource>(&mut library);

    library
}

pub fn create() -> Application {
    configure().create()
}
