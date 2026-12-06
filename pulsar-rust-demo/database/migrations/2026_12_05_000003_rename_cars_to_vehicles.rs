use laravel::db::AnyTransaction;

const VEHICLE_TYPE_COLUMNS: [(&str, &str, &str); 5] = [
    (
        "unavailabilities",
        "unavailable_type",
        "UPDATE unavailabilities SET unavailable_type = 'vehicle' WHERE unavailable_type = 'car'",
    ),
    (
        "taggables",
        "taggable_type",
        "UPDATE taggables SET taggable_type = 'vehicle' WHERE taggable_type = 'car'",
    ),
    ("media", "owner_type", "UPDATE media SET owner_type = 'vehicle' WHERE owner_type = 'car'"),
    ("media", "owner_kind", "UPDATE media SET owner_kind = 'vehicle' WHERE owner_kind = 'car'"),
    (
        "activity_log",
        "subject_type",
        "UPDATE activity_log SET subject_type = 'vehicle' WHERE subject_type = 'car'",
    ),
];

const SYNCED_VEHICLE_PERMISSIONS: [&str; 3] = [
    "DELETE FROM role_has_permissions WHERE permission_id IN (SELECT id FROM permissions WHERE name LIKE '%vehicles%' AND EXISTS (SELECT 1 FROM permissions original WHERE original.guard_name = permissions.guard_name AND original.name = replace(permissions.name, 'vehicles', 'cars')))",
    "DELETE FROM model_has_permissions WHERE permission_id IN (SELECT id FROM permissions WHERE name LIKE '%vehicles%' AND EXISTS (SELECT 1 FROM permissions original WHERE original.guard_name = permissions.guard_name AND original.name = replace(permissions.name, 'vehicles', 'cars')))",
    "DELETE FROM permissions WHERE name LIKE '%vehicles%' AND EXISTS (SELECT 1 FROM permissions original WHERE original.guard_name = permissions.guard_name AND original.name = replace(permissions.name, 'vehicles', 'cars'))",
];

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema().rename("cars", "vehicles").await?;
    tx.schema()
        .alter("reservations", |table| {
            table.rename_column("car_id", "vehicle_id");
        })
        .await?;

    for (table, column, rename) in VEHICLE_TYPE_COLUMNS {
        if !tx.schema().has_column(table, column).await? {
            continue;
        }
        tx.query(rename).statement().await?;
    }

    if !tx.schema().has_table("permissions").await? {
        return Ok(());
    }
    for statement in SYNCED_VEHICLE_PERMISSIONS {
        tx.query(statement).statement().await?;
    }
    tx.query("UPDATE permissions SET name = replace(name, 'cars', 'vehicles') WHERE name LIKE '%cars%'")
        .statement()
        .await?;

    Ok(())
}
