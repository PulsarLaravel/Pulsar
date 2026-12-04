use laravel::testing::prelude::*;

use serde_json::Value;

use app::http::handlers::sessions;
use app::models::User;

fn page_component(html: &str) -> String {
    let opening = r#"<script data-page="app" type="application/json">"#;
    let start = html.find(opening).expect("the root view embeds the page object") + opening.len();
    let length = html[start..]
        .find("</script>")
        .expect("the page object's script closes");
    let page: Value = serde_json::from_str(&html[start..start + length]).expect("the page object is JSON");

    page["component"].as_str().unwrap_or_default().to_owned()
}

#[laravel::test]
async fn guest_redirected_to_login(app: Application) -> laravel::Result<()> {
    app.get("/admin").await.assert_redirect_to_route(sessions::create, ());
    Ok(())
}

#[laravel::test]
async fn non_admin_forbidden(app: Application) -> laravel::Result<()> {
    let executive = User::factory().executive().create().await?;

    app.get("/admin").acting_as(&executive).await.assert_forbidden();
    Ok(())
}

#[laravel::test]
async fn admin_sees_hello_page(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    let response = app.get("/admin").acting_as(&admin).await;
    response.assert_ok().assert_see("/vendor/panel/");

    assert_eq!(page_component(&response.text()), "Panel/Hello");
    Ok(())
}

#[laravel::test]
async fn inertia_json_and_version_conflict(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.get("/admin")
        .acting_as(&admin)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await
        .assert_ok()
        .assert_header("x-inertia", "true")
        .assert_json_path("component", "Panel/Hello")
        .assert_json_path("props.message", "Admin panel is alive");

    app.get("/admin")
        .acting_as(&admin)
        .header("x-inertia", "true")
        .header("x-inertia-version", "stale")
        .await
        .assert_status(409)
        .assert_header_present("x-inertia-location");
    Ok(())
}

#[laravel::test]
async fn admin_logs_in_and_reaches_the_panel(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    let login = app
        .post("/login")
        .form([("email", admin.email.as_str()), ("password", "password")])
        .await;
    login.assert_redirect_to("/").assert_authenticated_as(&admin);

    let panel = app.get("/admin").with_cookies_from(&login).await;
    panel.assert_ok();

    assert_eq!(page_component(&panel.text()), "Panel/Hello");
    Ok(())
}

fn app_at_backoffice() -> Application {
    app::testing::configure().with_env("ADMIN_PATH", "backoffice/").create()
}

#[laravel::test(app = app_at_backoffice)]
async fn admin_path_from_environment_moves_the_panel(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    let response = app.get("/backoffice").acting_as(&admin).await;
    response.assert_ok();
    assert_eq!(page_component(&response.text()), "Panel/Hello");

    app.get("/admin").acting_as(&admin).await.assert_not_found();
    Ok(())
}
