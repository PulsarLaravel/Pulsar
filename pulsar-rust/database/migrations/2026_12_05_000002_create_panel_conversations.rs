use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("panel_conversations", |table| {
            table.id();
            table.string("user_id").index();
            table.string("team_id").nullable();
            table.string("resource");
            table.string("title");
            table.text("pending").nullable();
            table.timestamp("created_at");
            table.timestamp("updated_at");
        })
        .await?;
    tx.schema()
        .create("panel_messages", |table| {
            table.id();
            table.big_integer("conversation_id").index();
            table.string("role");
            table.text("content");
            table.text("display");
            table.timestamp("created_at");
        })
        .await
}
