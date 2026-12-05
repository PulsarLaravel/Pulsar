use laravel::Application;
use laravel::config::filesystems::LocalDisk;
use laravel::foundation::ApplicationBuilder;

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    for_testing(crate::configure())
}

pub fn configure_with(panel: panel::PanelServiceProvider<crate::models::User>) -> ApplicationBuilder {
    for_testing(crate::configure_with(panel))
}

fn for_testing(builder: ApplicationBuilder) -> ApplicationBuilder {
    builder
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("ADMIN_AI_PROVIDER", "none"),
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .with_config(|config, _| {
            let scratch = std::env::temp_dir().join(format!("pulsar-rust-demo-tests-{}", std::process::id()));
            config
                .filesystems
                .add_disk("local", LocalDisk::new(scratch.to_string_lossy().into_owned()));
        })
        .refresh_database()
}

/// Spreadsheets that write and read JSON, so tests can see the exact cells the panel produces.
pub fn json_spreadsheets() -> panel::Spreadsheets {
    panel::Spreadsheets::new(
        |format: &str, headers: &[String], rows: &[Vec<panel::Cell>]| {
            let rows: Vec<serde_json::Value> = rows
                .iter()
                .map(|row| serde_json::Value::Array(row.iter().map(cell_json).collect()))
                .collect();
            let sheet = serde_json::json!({ "format": format, "headers": headers, "rows": rows });

            Ok(sheet.to_string().into_bytes())
        },
        |format: &str, content: &[u8]| {
            let content = match format {
                "xlsx" => content.get(4..).unwrap_or_default(),
                _ => content,
            };
            let sheet: serde_json::Value = serde_json::from_slice(content)?;
            let headers = sheet["headers"]
                .as_array()
                .map(|headers| {
                    headers
                        .iter()
                        .map(|header| header.as_str().unwrap_or_default().to_owned())
                        .collect()
                })
                .unwrap_or_default();
            let rows = sheet["rows"]
                .as_array()
                .map(|rows| {
                    rows.iter()
                        .map(|row| {
                            row.as_array()
                                .map(|cells| cells.iter().map(json_cell).collect())
                                .unwrap_or_default()
                        })
                        .collect()
                })
                .unwrap_or_default();

            Ok((headers, rows))
        },
    )
}

fn cell_json(cell: &panel::Cell) -> serde_json::Value {
    match cell {
        panel::Cell::Empty => serde_json::Value::Null,
        panel::Cell::Integer(number) => serde_json::json!(number),
        panel::Cell::Number(number) => serde_json::json!(number),
        panel::Cell::Text(text) => serde_json::json!(text),
        panel::Cell::DateTime(moment) => serde_json::json!({ "datetime": moment }),
    }
}

fn json_cell(value: &serde_json::Value) -> panel::Cell {
    if let Some(number) = value.as_i64().filter(|_| !value.is_f64()) {
        return panel::Cell::Integer(number);
    }
    if let Some(number) = value.as_f64() {
        return panel::Cell::Number(number);
    }
    if let Some(text) = value.as_str() {
        return panel::Cell::Text(text.to_owned());
    }
    if let Some(moment) = value["datetime"].as_str() {
        return panel::Cell::DateTime(moment.to_owned());
    }

    panel::Cell::Empty
}
