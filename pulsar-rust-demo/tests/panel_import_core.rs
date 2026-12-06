use laravel::http::client::Attachment;
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use spatie_activitylog::Activity;

use app::models::{User, Vehicle};
use app::seeders;

const IMPORT_HEADERS: [&str; 12] = [
    "id",
    "year",
    "make",
    "model",
    "vin",
    "license_plate",
    "location_id",
    "mileage",
    "fuel_type",
    "seats",
    "status",
    "updated_at",
];

fn app_with_sheets() -> Application {
    app::testing::configure_with(app::panel().spreadsheets(app::testing::json_spreadsheets())).create()
}

fn app_without_sheets() -> Application {
    app::testing::configure_with(app::panel_with::<app::admin::FleetPermissions>()).create()
}

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

fn new_vehicle_row(vin: &str, plate: &str) -> Value {
    json!([
        null,
        "2024",
        "Tesla",
        "Model 3",
        vin,
        plate,
        "1",
        "0",
        "ev",
        "5",
        "available",
        "2026-01-01T00:00:00Z"
    ])
}

fn sheet(headers: &[&str], rows: Value) -> Attachment {
    Attachment::from_data(
        json!({ "headers": headers, "rows": rows }).to_string().into_bytes(),
        "vehicles.csv",
    )
}

async fn import_problems(app: &Application, user: &User, file: Option<Attachment>) -> Vec<String> {
    let request = app
        .post("/admin/resources/vehicles/import")
        .acting_as(user)
        .header("accept", "application/json");
    let response = match file {
        Some(file) => request.attach("file", file).await,
        None => request.await,
    };
    assert_eq!(response.status(), 422, "import: {}", response.text());
    let answer: Value = response.json();

    let messages = answer["errors"]["import"].as_array().cloned().unwrap_or_default();
    assert_eq!(messages.len(), 1, "import errors = {messages:?}, want one message");

    messages[0]
        .as_str()
        .unwrap_or_default()
        .split('\n')
        .map(str::to_owned)
        .collect()
}

async fn import_toast(app: &Application, user: &User, file: Attachment) -> String {
    let response = app
        .post("/admin/resources/vehicles/import")
        .acting_as(user)
        .attach("file", file)
        .await;
    assert_eq!(response.status(), 302, "import didn't redirect: {}", response.text());
    let location = response.header("location").unwrap_or_default();
    assert!(
        location.ends_with("/admin/resources/vehicles"),
        "redirected to {location}"
    );
    let page = app
        .get("/admin/resources/vehicles")
        .acting_as(user)
        .with_cookies_from(&response)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;
    let payload: Value = serde_json::from_str(&page.text()).expect("a page object");

    payload["flash"]["toast"]
        .as_str()
        .or_else(|| payload["props"]["flash"]["toast"].as_str())
        .unwrap_or_default()
        .to_owned()
}

async fn find_vehicle(id: u64) -> laravel::Result<Vehicle> {
    Vehicle::query().filter(Vehicle::id.eq(id)).first_or_fail().await
}

async fn vehicle_by_vin(vin: &str) -> laravel::Result<Option<Vehicle>> {
    Vehicle::query().filter(Vehicle::vin.eq(vin)).first().await
}

async fn page_at(app: &Application, user: &User, path: &str) -> Value {
    let response = app
        .get(path)
        .acting_as(user)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;
    assert_eq!(response.status(), 200, "{path} is not OK: {}", response.text());
    serde_json::from_str(&response.text()).expect("a page object")
}

#[laravel::test(app = app_with_sheets)]
async fn import_creates_and_updates_records(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let original = find_vehicle(1).await?;
    let update = json!([
        1,
        original.year,
        original.make,
        original.model,
        original.vin,
        original.license_plate,
        original.location_id,
        81234.0,
        original.fuel_type,
        original.seats,
        "maintenance",
        "1999-01-01T00:00:00Z"
    ]);

    let toast = import_toast(
        &app,
        &admin,
        sheet(
            &IMPORT_HEADERS,
            json!([new_vehicle_row("5YJ3E1EA7KF000001", "IMP-001"), update]),
        ),
    )
    .await;

    assert_eq!(toast, "Imported 2 vehicles.");
    let created = vehicle_by_vin("5YJ3E1EA7KF000001").await?.expect("the new vehicle");
    assert_eq!(
        (created.make.as_str(), created.year, created.location_id),
        ("Tesla", 2024, 1)
    );
    let updated = find_vehicle(1).await?;
    assert_eq!(updated.mileage, 81234);
    assert_eq!(updated.status, original.status);
    Ok(())
}

#[laravel::test(app = app_with_sheets)]
async fn import_updates_only_the_given_columns(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let before = find_vehicle(1).await?;

    let toast = import_toast(&app, &admin, sheet(&["id", "mileage"], json!([["1", "90000"]]))).await;

    let after = find_vehicle(1).await?;
    assert_eq!(toast, "Imported 1 vehicle.");
    assert_eq!(after.mileage, 90000);
    assert_eq!((after.make, after.vin), (before.make, before.vin));
    Ok(())
}

#[laravel::test(app = app_with_sheets)]
async fn import_reads_typed_and_escaped_cells(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    import_toast(
        &app,
        &admin,
        sheet(
            &[" id ", "mileage", "notes"],
            json!([[1.0, 45001.0, "'=1+1"], [2, "46000.0", "'-2"]]),
        ),
    )
    .await;

    let first = find_vehicle(1).await?;
    let second = find_vehicle(2).await?;
    assert_eq!((first.mileage, first.notes.as_str()), (45001, "=1+1"));
    assert_eq!((second.mileage, second.notes.as_str()), (46000, "-2"));
    Ok(())
}

#[laravel::test(app = app_with_sheets)]
async fn xlsx_import_keeps_the_leading_quote(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let mut content = b"PK\x03\x04".to_vec();
    content.extend(
        json!({ "headers": ["id", "notes"], "rows": [[1, "'quoted"]] })
            .to_string()
            .into_bytes(),
    );

    import_toast(&app, &admin, Attachment::from_data(content, "vehicles.xlsx")).await;

    assert_eq!(find_vehicle(1).await?.notes, "'quoted");
    Ok(())
}

#[laravel::test(app = app_with_sheets)]
async fn import_skips_empty_rows(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let toast = import_toast(
        &app,
        &admin,
        sheet(&["id", "mileage"], json!([[null, ""], ["1", "90001"], ["", null]])),
    )
    .await;

    assert_eq!(toast, "Imported 1 vehicle.");
    Ok(())
}

#[laravel::test(app = app_with_sheets)]
async fn import_names_every_problem_row_and_saves_nothing(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let before = Vehicle::query().count().await?;
    let original = find_vehicle(1).await?;
    let rows = json!([
        new_vehicle_row("5YJ3E1EA7KF000001", "IMP-001"),
        new_vehicle_row("", "IMP-002"),
        [
            "1",
            "2020",
            "Volvo",
            "XC40",
            "YV1XZ16A1L1000001",
            "VOL-001",
            "1",
            "lots",
            "ev",
            "5",
            "",
            ""
        ],
        new_vehicle_row("5YJ3E1EA7KF000001", "IMP-003"),
    ]);

    let problems = import_problems(&app, &admin, Some(sheet(&IMPORT_HEADERS, rows))).await;

    assert_eq!(
        problems,
        [
            "Row 3: The vin field is required.",
            "Row 4: The mileage field must be a whole number.",
            "Row 5: The vin has already been taken.",
        ]
    );
    assert_eq!(Vehicle::query().count().await?, before);
    assert_eq!(find_vehicle(1).await?.make, original.make);
    Ok(())
}

#[laravel::test(app = app_with_sheets)]
async fn import_stops_listing_after_twenty_problems(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let rows: Vec<Value> = (0..25).map(|_| json!(["1", "lots"])).collect();

    let problems = import_problems(&app, &admin, Some(sheet(&["id", "mileage"], json!(rows)))).await;

    assert_eq!(problems.len(), 21);
    assert_eq!(problems[0], "Row 2: The mileage field must be a whole number.");
    assert_eq!(problems[20], "…and 5 more.");
    Ok(())
}

#[laravel::test(app = app_with_sheets)]
async fn import_refuses_unknown_columns(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let problems = import_problems(
        &app,
        &admin,
        Some(sheet(
            &["id", "mileage", "colour", "mileage"],
            json!([["1", "5", "red", "6"]]),
        )),
    )
    .await;

    assert_eq!(
        problems,
        [
            "The file has an unknown column \"colour\".",
            "The file has a repeated column \"mileage\"."
        ]
    );
    Ok(())
}

#[laravel::test(app = app_with_sheets)]
async fn import_checks_the_file(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let many: Vec<Value> = (0..1001).map(|_| json!(["1", "5"])).collect();
    let cases = [
        (None, "The file field is required."),
        (
            Some(Attachment::from_data(vec![0xff, 0xfe, 0x00, 0x81], "vehicles.csv")),
            "The file field must be a file of type: csv, xlsx.",
        ),
        (
            Some(Attachment::from_data(vec![b'a'; 5 * 1024 * 1024 + 1], "vehicles.csv")),
            "The file field must not be greater than 5120 kilobytes.",
        ),
        (
            Some(Attachment::from_data(b"broken".to_vec(), "vehicles.csv")),
            "The file could not be read.",
        ),
        (Some(sheet(&["id", "mileage"], json!([]))), "The file has no rows."),
        (
            Some(sheet(&["id", "mileage"], json!(many))),
            "The file may not have more than 1000 rows.",
        ),
    ];

    for (file, want) in cases {
        let problems = import_problems(&app, &admin, file).await;
        assert_eq!(problems, [want]);
    }
    Ok(())
}

#[laravel::test(app = app_with_sheets)]
async fn import_keeps_to_the_scope_and_policies(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let coordinator = user("coordinator@acme.test").await?;
    let viewer = user("robert@acme.test").await?;
    let everyone = page_at(&app, &admin, "/admin/resources/vehicles").await["props"]["rows"].clone();
    let theirs = page_at(&app, &coordinator, "/admin/resources/vehicles").await["props"]["rows"].clone();
    let outside = everyone
        .as_array()
        .expect("rows")
        .iter()
        .map(|row| row["id"].as_u64().expect("an id"))
        .find(|id| {
            !theirs
                .as_array()
                .expect("rows")
                .iter()
                .any(|row| row["id"] == json!(id))
        })
        .expect("a vehicle outside the coordinator's scope");

    let scoped = import_problems(
        &app,
        &coordinator,
        Some(sheet(&["id", "mileage"], json!([[outside.to_string(), "5"]]))),
    )
    .await;
    let refused = import_problems(
        &app,
        &viewer,
        Some(sheet(
            &IMPORT_HEADERS,
            json!([new_vehicle_row("5YJ3E1EA7KF000009", "IMP-009")]),
        )),
    )
    .await;

    assert_eq!(scoped, ["Row 2: The selected id is invalid."]);
    assert_eq!(refused, ["Row 2: This action is unauthorized."]);
    Ok(())
}

#[laravel::test(app = app_with_sheets)]
async fn import_url_needs_create(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let viewer = user("robert@acme.test").await?;

    let allowed = page_at(&app, &admin, "/admin/resources/vehicles").await;
    let refused = page_at(&app, &viewer, "/admin/resources/vehicles").await;

    assert_eq!(allowed["props"]["import_url"], "/admin/resources/vehicles/import");
    assert_eq!(refused["props"]["import_url"], Value::Null);
    Ok(())
}

#[laravel::test(app = app_without_sheets)]
async fn import_needs_the_integration(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    app.post("/admin/resources/vehicles/import")
        .acting_as(&admin)
        .attach("file", sheet(&["id"], json!([["1"]])))
        .await
        .assert_status(404);
    Ok(())
}

#[laravel::test(app = app_with_sheets)]
async fn import_logs_activity_for_each_record(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let before = Activity::query().count().await?;

    import_toast(
        &app,
        &admin,
        sheet(
            &IMPORT_HEADERS,
            json!([
                new_vehicle_row("5YJ3E1EA7KF000001", "IMP-001"),
                new_vehicle_row("5YJ3E1EA7KF000002", "IMP-002")
            ]),
        ),
    )
    .await;

    let logged = Activity::query().order_by(Activity::id).get().await?;
    let created = logged
        .iter()
        .skip(before as usize)
        .filter(|row| row.event.as_deref() == Some("created") && row.subject_type.as_deref() == Some("vehicle"))
        .count();
    assert_eq!(created, 2);
    Ok(())
}

#[laravel::test(app = app_with_sheets)]
async fn every_import_problem_reaches_the_browser(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let response = app
        .post("/admin/resources/vehicles/import")
        .acting_as(&admin)
        .from("/admin/resources/vehicles")
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .attach("file", sheet(&["id", "mileage"], json!([["1", "lots"], ["2", "many"]])))
        .await;
    let page = app
        .get("/admin/resources/vehicles")
        .acting_as(&admin)
        .with_cookies_from(&response)
        .header("x-inertia", "true")
        .header("x-inertia-version", panel::asset_version())
        .await;
    let payload: Value = serde_json::from_str(&page.text()).expect("a page object");

    assert_eq!(
        payload["props"]["errors"]["import"],
        "Row 2: The mileage field must be a whole number.\nRow 3: The mileage field must be a whole number."
    );
    Ok(())
}
