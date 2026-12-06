use laravel::db::seeder;
use laravel::model::create;

use crate::models::User;

#[seeder(without_events)]
pub async fn demo_admin() -> laravel::Result<()> {
    super::fleet().await?;

    create_demo_admin().await
}

pub(super) async fn create_demo_admin() -> laravel::Result<()> {
    let admin = create!(User {
        name: "Example Admin",
        email: "admin@example.com",
        email_verified_at: laravel::now(),
        password: "password",
        title: "Super Admin",
    })
    .await?;
    crate::admin::assign_role(&admin, crate::policies::SYSTEM_TEAM, "super-admin").await?;

    Ok(())
}
