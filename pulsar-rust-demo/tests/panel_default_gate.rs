use laravel::testing::prelude::*;

use app::models::User;
use app::seeders;

fn without_gate(environment: &'static str) -> Application {
    let panel = panel::PanelServiceProvider::new()
        .name("Fleet Rust")
        .replacing_inertia::<app::http::middleware::HandleInertiaRequests>()
        .resource::<app::admin::VehiclesResource>();

    app::testing::configure_with(panel)
        .with_envs([("APP_ENV", environment)])
        .create()
}

fn testing_app() -> Application {
    without_gate("testing")
}

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

#[laravel::test(app = testing_app)]
async fn without_a_gate_other_environments_refuse_everyone(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.get("/admin").acting_as(&admin).await.assert_status(403);
    Ok(())
}
