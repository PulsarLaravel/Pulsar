use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("panel_tokens", |table| {
            table.id();
            table.string("user_id").index();
            table.string("team_id").nullable();
            table.string("name");
            table.string("token_hash").unique();
            table.timestamp("last_used_at").nullable();
            table.timestamp("created_at");
        })
        .await
}
