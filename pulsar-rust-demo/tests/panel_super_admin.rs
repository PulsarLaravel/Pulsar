use laravel::testing::prelude::*;
use serde_json::{Value, json};
use spatie_permission::{Registrar, TeamRole};

use app::models::User;
use app::seeders;

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

async fn holds_super_admin(user: &User) -> laravel::Result<bool> {
    let registrar = laravel::resolve::<Registrar<TeamRole>>().await?;

    registrar.for_model(user)?.for_team("0")?.has_role("super-admin").await
}

async fn system_manager() -> laravel::Result<User> {
    let coordinator = user("coordinator@acme.test").await?;
    let registrar = laravel::resolve::<Registrar<TeamRole>>().await?;
    registrar
        .for_model(&coordinator)?
        .for_team("0")?
        .assign_role("fleet-manager")
        .await?;

    Ok(coordinator)
}

async fn put_roles(app: &Application, editor: &User, target: &User, roles: Value) -> u16 {
    app.put(format!("/admin/resources/users/{}", target.id))
        .acting_as(editor)
        .with_session(json!({ "panel": { "team": "0" } }))
        .json(json!({ "roles": roles }))
        .await
        .status()
        .as_u16()
}

#[laravel::test]
async fn a_manager_cant_make_themselves_super_admin(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = system_manager().await?;

    let status = put_roles(
        &app,
        &coordinator,
        &coordinator,
        json!(["fleet-manager", "super-admin"]),
    )
    .await;

    assert_eq!(status, 422);
    assert!(!holds_super_admin(&coordinator).await?);
    Ok(())
}

#[laravel::test]
async fn a_manager_cant_demote_a_super_admin(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = system_manager().await?;
    let admin = user("admin@fleet.test").await?;

    let status = put_roles(&app, &coordinator, &admin, json!([])).await;

    assert_eq!(status, 422);
    assert!(holds_super_admin(&admin).await?);
    Ok(())
}

#[laravel::test]
async fn a_super_admin_can_grant_super_admin(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let coordinator = system_manager().await?;
    let admin = user("admin@fleet.test").await?;

    let status = put_roles(&app, &admin, &coordinator, json!(["fleet-manager", "super-admin"])).await;

    assert_eq!(status, 302);
    assert!(holds_super_admin(&coordinator).await?);
    Ok(())
}
