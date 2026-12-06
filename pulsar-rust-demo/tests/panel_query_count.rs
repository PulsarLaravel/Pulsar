use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use laravel::db;
use laravel::testing::prelude::*;
use serde_json::Value;

use app::models::{User, Vehicle};
use app::seeders;

#[laravel::test]
async fn belongs_to_titles_load_in_one_query(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = User::query()
        .filter(User::email.eq("admin@fleet.test"))
        .first_or_fail()
        .await?;
    for index in 0..30u64 {
        laravel::model::create!(Vehicle {
            location_id: index % 3 + 1,
            year: 2024,
            make: "Volvo",
            model: "XC90",
            vin: format!("BULK{index:013}"),
            license_plate: format!("BULK-{index:04}"),
            color: "#1e3a8a",
            mileage: 1,
            fuel_type: "gas",
            seats: 5,
            status: "available",
        })
        .await?;
    }
    let counting = Arc::new(AtomicBool::new(false));
    let location_queries = Arc::new(AtomicUsize::new(0));
    {
        let counting = counting.clone();
        let location_queries = location_queries.clone();
        db::listen(move |query| {
            if counting.load(Ordering::SeqCst) && query.sql.contains("locations") {
                location_queries.fetch_add(1, Ordering::SeqCst);
            }
        });
    }

    counting.store(true, Ordering::SeqCst);
    let response = app
        .get("/admin/resources/vehicles")
        .acting_as(&admin)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;
    counting.store(false, Ordering::SeqCst);

    let page: Value = serde_json::from_str(&response.text()).expect("a page object");
    assert_eq!(page["props"]["rows"].as_array().map(Vec::len), Some(25));
    assert_eq!(
        location_queries.load(Ordering::SeqCst),
        2,
        "one query for the row titles and one for the Location filter's options"
    );
    Ok(())
}
