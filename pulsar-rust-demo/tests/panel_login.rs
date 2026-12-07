use laravel::testing::prelude::*;

use serde_json::Value;

use app::models::User;

fn page_object(html: &str) -> Value {
    let opening = r#"<script data-page="app" type="application/json">"#;
    let start = html.find(opening).expect("the root view embeds the page object") + opening.len();
    let length = html[start..]
        .find("</script>")
        .expect("the page object's script closes");

    serde_json::from_str(&html[start..start + length]).expect("the page object is JSON")
}

fn fleet_app_at_backoffice() -> Application {
    app::testing::configure().with_env("ADMIN_PATH", "backoffice/").create()
}

#[laravel::test]
async fn guest_redirected_to_panel_login(app: Application) -> laravel::Result<()> {
    app.get("/admin").await.assert_redirect_to("/admin/login");
    Ok(())
}

#[laravel::test]
async fn login_page_renders_with_shared_props(app: Application) -> laravel::Result<()> {
    let response = app.get("/admin/login").await;
    response.assert_ok();

    let page = page_object(&response.text());
    assert_eq!(page["component"], "Panel/Login");
    assert_eq!(
        page["props"]["panel"],
        serde_json::json!({ "name": "Fleet Rust", "path": "/admin", "tokens_url": "/admin/tokens", "ai_url": null, "live": null })
    );
    assert_eq!(page["props"]["auth"]["user"], Value::Null);
    assert_eq!(page["props"]["navigation"], serde_json::json!([]));
    Ok(())
}

#[laravel::test]
async fn admin_signs_in_and_returns_to_intended_page(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    let guest = app.get("/admin").await;
    guest.assert_redirect_to("/admin/login");

    app.post("/admin/login")
        .with_cookies_from(&guest)
        .form([("email", admin.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_to("/admin")
        .assert_authenticated_as(&admin);
    Ok(())
}

#[laravel::test]
async fn intended_url_outside_panel_ignored(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.post("/admin/login")
        .with_session(serde_json::json!({ "url.intended": "/somewhere-else" }))
        .form([("email", admin.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_to("/admin")
        .assert_authenticated_as(&admin);
    Ok(())
}

#[laravel::test]
async fn wrong_password_shows_credentials_error(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.post("/admin/login")
        .from("/admin/login")
        .form([("email", admin.email.as_str()), ("password", "wrong")])
        .await
        .assert_redirect_back()
        .assert_invalid_messages(&[("email", "These credentials do not match our records.")])
        .assert_guest();
    Ok(())
}

#[laravel::test]
async fn failed_logins_are_throttled(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    for _ in 0..5 {
        app.post("/admin/login")
            .form([("email", admin.email.as_str()), ("password", "wrong")])
            .await;
    }

    app.post("/admin/login")
        .from("/admin/login")
        .form([("email", admin.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_back()
        .assert_invalid_messages(&[("email", "Too many login attempts.")])
        .assert_guest();
    Ok(())
}

#[laravel::test]
async fn signed_in_visitor_skips_login_page(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    app.get("/admin/login")
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin");
    Ok(())
}

#[laravel::test]
async fn non_admin_signs_in_and_gets_forbidden(app: Application) -> laravel::Result<()> {
    let executive = User::factory().executive().create().await?;

    let login = app
        .post("/admin/login")
        .form([("email", executive.email.as_str()), ("password", "password")])
        .await;
    login.assert_redirect_to("/admin");

    app.get("/admin").with_cookies_from(&login).await.assert_forbidden();
    Ok(())
}

#[laravel::test]
async fn logout_ends_the_session(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;

    let logout = app.post("/admin/logout").acting_as(&admin).await;
    logout.assert_redirect_to("/admin/login").assert_guest();

    app.get("/admin")
        .with_cookies_from(&logout)
        .await
        .assert_redirect_to("/admin/login");
    Ok(())
}

#[laravel::test]
async fn app_shared_props_do_not_leak_into_panel(app: Application) -> laravel::Result<()> {
    let response = app.get("/admin/login").await;
    let page = page_object(&response.text());

    assert!(
        page["props"].get("name").is_none(),
        "the app's own share must not reach the panel"
    );
    assert_eq!(page["props"]["support_email"], "help@fleet.test");
    Ok(())
}

#[laravel::test(app = fleet_app_at_backoffice)]
async fn panel_login_follows_admin_path(app: Application) -> laravel::Result<()> {
    app.get("/backoffice/login").await.assert_ok();
    app.get("/admin/login").await.assert_not_found();
    Ok(())
}

fn app_without_replacing_inertia() -> Application {
    Application::configure()
        .with_providers(|providers| {
            providers.add(panel::PanelServiceProvider::<User>::new());
        })
        .create()
}

#[laravel::test(app = app_without_replacing_inertia)]
#[should_panic(expected = "replacing_inertia")]
async fn boot_fails_without_replacing_inertia(_app: Application) {}

#[laravel::test]
async fn the_page_shell_applies_the_stored_theme_before_paint(app: Application) -> laravel::Result<()> {
    let response = app.get("/admin/login").await;
    response.assert_ok();

    let body = response.text();
    let head = body.split("</head>").next().unwrap_or_default();
    assert!(head.contains("localStorage.getItem('pulsar:theme')"), "the <head> doesn't read the stored theme:\n{head}");
    Ok(())
}
