use laravel::db::seeder;
use laravel::model::create;

use crate::models::User;

#[seeder(default, without_events)]
pub async fn demo_admin() -> laravel::Result<()> {
    super::fleet().await?;

    create!(User {
        name: "Example Admin",
        email: "admin@example.com",
        email_verified_at: laravel::now(),
        password: "password",
        is_admin: true,
        title: "Super Admin",
    })
    .await?;

    Ok(())
}
