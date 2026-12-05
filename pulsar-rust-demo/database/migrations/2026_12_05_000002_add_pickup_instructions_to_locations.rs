use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("locations", |table| {
            table.json("pickup_instructions").default("{}");
        })
        .await
}
