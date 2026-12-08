use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("panel_notifications", |table| {
            table.string("id").primary();
            table.string("user_id").index();
            table.string("team_id").nullable();
            table.string("type");
            table.string("icon");
            table.text("message");
            table.string("action_label").nullable();
            table.string("action_url").nullable();
            table.boolean("action_new_tab").default(false);
            table.timestamp("read_at").nullable();
            table.timestamp("created_at");
            table.index(["user_id", "created_at"]);
        })
        .await
}
