use std::path::Path;
use std::sync::Once;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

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

/// Each test app gets its own in-memory database. With a SQLite file,
/// `refresh_database` leases a numbered copy of it, and a test that boots just
/// as another one ends can claim the copy before the old connection has
/// released its write lock, failing with "database is locked" (seen about
/// twice in 80 runs of one test binary). An in-memory database has no copy to
/// share, and also leaves the dev database untouched.
const IN_MEMORY_DATABASE: &str = "sqlite::memory:";

static SCRATCH_APPS: AtomicU64 = AtomicU64::new(0);

static STALE_SCRATCH: Once = Once::new();

const STALE_AFTER: Duration = Duration::from_secs(600);

fn remove_stale_scratch(parent: &Path) {
    let Ok(entries) = std::fs::read_dir(parent) else {
        return;
    };
    let own = format!("{}-", std::process::id());
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let stale = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|modified| modified.elapsed().ok())
            .is_some_and(|age| age > STALE_AFTER);
        if stale && !name.starts_with(&own) {
            std::fs::remove_dir_all(entry.path()).ok();
        }
    }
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
            ("DATABASE_URL", IN_MEMORY_DATABASE),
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
            let parent = std::env::temp_dir().join("pulsar-rust-demo-tests");
            STALE_SCRATCH.call_once(|| remove_stale_scratch(&parent));
            let app = SCRATCH_APPS.fetch_add(1, Ordering::Relaxed);
            let scratch = parent.join(format!("{}-{app}", std::process::id()));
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
