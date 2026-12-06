use laravel::db::seeder;

#[seeder(default, without_events)]
pub async fn showcase() -> laravel::Result<()> {
    super::fleet().await?;
    super::fleet::seed_showcase_data(laravel::now().timestamp()).await?;

    super::demo_admin::create_demo_admin().await
}
