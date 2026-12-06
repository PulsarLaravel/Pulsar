use laravel::http::client::Attachment;
use laravel::testing::prelude::*;
use panel::Cell;
use serde_json::{Value, json};

use app::models::{User, Vehicle};
use app::seeders;

async fn user(email: &str) -> laravel::Result<User> {
    User::query().filter(User::email.eq(email)).first_or_fail().await
}

fn timestamp(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 20
        && bytes.iter().enumerate().all(|(index, byte)| match index {
            4 | 7 => *byte == b'-',
            10 => *byte == b'T',
            13 | 16 => *byte == b':',
            19 => *byte == b'Z',
            _ => byte.is_ascii_digit(),
        })
}

fn text_of(cell: &Cell) -> Value {
    let text = match cell {
        Cell::Empty => String::new(),
        Cell::Integer(number) => number.to_string(),
        Cell::Number(number) => number.to_string(),
        Cell::Text(text) | Cell::DateTime(text) => text.clone(),
    };
    if timestamp(&text) {
        return json!("1970-01-01T00:00:00Z");
    }

    json!(text)
}

async fn exported_csv(app: &Application, user: &User) -> (Vec<String>, Vec<Vec<Cell>>, Vec<u8>) {
    let response = app.get("/admin/resources/vehicles/export/csv").acting_as(user).await;
    assert_eq!(response.status(), 200, "export: {}", response.text());
    response.assert_download("vehicles.csv");
    let content = response.text().into_bytes();
    let (headers, rows) = panel::spreadsheet::simple_excel()
        .read("csv", &content)
        .expect("the export reads back");

    (headers, rows, content)
}

fn comparable(headers: &[String], rows: &[Vec<Cell>]) -> Value {
    json!({
        "headers": headers,
        "rows": rows.iter().map(|row| row.iter().map(text_of).collect::<Vec<_>>()).collect::<Vec<_>>(),
    })
}

async fn import_toast(app: &Application, user: &User, file: Attachment) -> String {
    let response = app
        .post("/admin/resources/vehicles/import")
        .acting_as(user)
        .attach("file", file)
        .await;
    assert_eq!(response.status(), 302, "import didn't redirect: {}", response.text());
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

#[laravel::test]
async fn csv_export_matches_the_shared_fixture(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let (headers, rows, _) = exported_csv(&app, &admin).await;

    let fixture = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../conformance/fixtures/vehicles-export.json"
    ))
    .expect("the shared fixture");
    let want: Value = serde_json::from_str(&fixture).expect("JSON");
    assert_eq!(comparable(&headers, &rows), want);
    Ok(())
}

#[laravel::test]
async fn exports_import_back_unchanged(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;

    let xlsx = app.get("/admin/resources/vehicles/export/xlsx").acting_as(&admin).await;
    assert_eq!(xlsx.status(), 200);
    xlsx.assert_download("vehicles.xlsx");
    assert!(xlsx.text().starts_with("PK"));
    let (headers, rows, csv) = exported_csv(&app, &admin).await;
    let workbook = panel::spreadsheet::simple_excel()
        .write("xlsx", &headers, &rows)
        .expect("an xlsx file");

    for (format, content) in [("csv", csv), ("xlsx", workbook)] {
        let toast = import_toast(
            &app,
            &admin,
            Attachment::from_data(content, format!("vehicles.{format}")),
        )
        .await;
        let (after_headers, after_rows, _) = exported_csv(&app, &admin).await;

        assert_eq!(toast, "Imported 12 vehicles.", "{format}");
        assert_eq!(
            comparable(&headers, &rows),
            comparable(&after_headers, &after_rows),
            "{format}"
        );
    }
    Ok(())
}

#[laravel::test]
async fn xlsx_import_creates_a_vehicle(app: Application) -> laravel::Result<()> {
    app.seed(seeders::fleet).await;
    let admin = user("admin@fleet.test").await?;
    let headers: Vec<String> = [
        "year",
        "make",
        "model",
        "vin",
        "license_plate",
        "location_id",
        "mileage",
        "fuel_type",
        "seats",
    ]
    .map(str::to_owned)
    .to_vec();
    let row = vec![
        Cell::Integer(2025),
        Cell::Text("Polestar".to_owned()),
        Cell::Text("2".to_owned()),
        Cell::Text("LPSVSEDEEML000001".to_owned()),
        Cell::Text("PLS-002".to_owned()),
        Cell::Integer(1),
        Cell::Integer(10),
        Cell::Text("ev".to_owned()),
        Cell::Integer(5),
    ];
    let content = panel::spreadsheet::simple_excel()
        .write("xlsx", &headers, &[row])
        .expect("an xlsx file");

    let toast = import_toast(&app, &admin, Attachment::from_data(content, "new.xlsx")).await;

    let vehicle = Vehicle::query()
        .filter(Vehicle::vin.eq("LPSVSEDEEML000001"))
        .first_or_fail()
        .await?;
    assert_eq!(toast, "Imported 1 vehicle.");
    assert_eq!((vehicle.year, vehicle.seats), (2025, 5));
    Ok(())
}

#[test]
fn unreadable_files_fail() {
    assert!(
        panel::spreadsheet::simple_excel()
            .read("xlsx", b"PK\x03\x04 not really")
            .is_err()
    );
}
