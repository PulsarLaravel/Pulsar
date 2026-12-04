use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("companies", |table| {
            table.id();
            table.string("name");
            table.string("primary_contact").default("");
            table.string("phone").default("");
            table.string("website").default("");
            table.text("notes").default("");
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("locations", |table| {
            table.id();
            table.foreign_id("company_id").constrained().cascade_on_delete();
            table.string("name");
            table.string("address");
            table.string("city");
            table.string("timezone");
            table.string("phone").default("");
            table.json("opening_hours");
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("cars", |table| {
            table.id();
            table.foreign_id("location_id").constrained().cascade_on_delete();
            table.integer("year");
            table.string("make");
            table.string("model");
            table.string("vin").unique();
            table.string("license_plate").unique();
            table.string("color").default("");
            table.integer("mileage").default(0);
            table.string("fuel_type");
            table.integer("seats").default(4);
            table.string("status").default("available");
            table.text("notes").default("");
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("drivers", |table| {
            table.id();
            table.foreign_id("location_id").constrained().cascade_on_delete();
            table.string("name");
            table.string("phone").default("");
            table.string("email").default("");
            table.string("license_number");
            table.date("license_expiry");
            table.decimal("rating", 3, 2).default("5.00");
            table.string("status").default("active");
            table.timestamps();
        })
        .await?;

    tx.schema()
        .alter("users", |table| {
            table.foreign_id("company_id").nullable().constrained().null_on_delete();
            table.boolean("is_admin").default(false);
            table.string("title").default("");
            table.string("phone").default("");
        })
        .await?;

    tx.schema()
        .create("reservations", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("car_id").constrained().cascade_on_delete();
            table.foreign_id("driver_id").nullable().constrained().null_on_delete();
            table.timestamp("starts_at");
            table.timestamp("ends_at");
            table.string("status").default("pending");
            table.string("flight_number").nullable();
            table.timestamp("arrival_at").nullable();
            table.timestamp("check_out_at").nullable();
            table.integer("check_out_odometer").nullable();
            table.integer("check_out_fuel").nullable();
            table.text("check_out_notes").default("");
            table.timestamp("check_in_at").nullable();
            table.integer("check_in_odometer").nullable();
            table.integer("check_in_fuel").nullable();
            table.text("check_in_notes").default("");
            table.text("damage_report").nullable();
            table.timestamps();

            table.index(["car_id", "starts_at"]);
            table.index(["driver_id", "starts_at"]);
        })
        .await?;

    tx.schema()
        .create("unavailabilities", |table| {
            table.id();
            table.morphs("unavailable");
            table.timestamp("starts_at");
            table.timestamp("ends_at");
            table.string("reason");
            table.text("notes").default("");
            table.timestamps();
        })
        .await
}
