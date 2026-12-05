use std::collections::HashMap;
use std::sync::Arc;

use laravel::auth::{Auth, Authenticatable};
use laravel::container::Inject;
use laravel::http::{IntoResponse, Response, UploadedFile, header};
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde::Deserialize;
use serde_json::Value;

use crate::resource::Registry;

#[cfg(feature = "spatie-simple-excel")]
mod simple_excel;
#[cfg(feature = "spatie-simple-excel")]
pub use simple_excel::simple_excel;

#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Empty,
    Integer(i64),
    Number(f64),
    Text(String),
    DateTime(String),
}

type Writer = dyn Fn(&str, &[String], &[Vec<Cell>]) -> laravel::Result<Vec<u8>> + Send + Sync;

type Reader = dyn Fn(&str, &[u8]) -> laravel::Result<(Vec<String>, Vec<Vec<Cell>>)> + Send + Sync;

#[derive(Clone)]
pub struct Spreadsheets {
    write: Arc<Writer>,
    read: Arc<Reader>,
}

impl Spreadsheets {
    pub fn new(
        write: impl Fn(&str, &[String], &[Vec<Cell>]) -> laravel::Result<Vec<u8>>
        + Send
        + Sync
        + 'static,
        read: impl Fn(&str, &[u8]) -> laravel::Result<(Vec<String>, Vec<Vec<Cell>>)>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        Self {
            write: Arc::new(write),
            read: Arc::new(read),
        }
    }

    pub fn write(
        &self,
        format: &str,
        headers: &[String],
        rows: &[Vec<Cell>],
    ) -> laravel::Result<Vec<u8>> {
        (self.write)(format, headers, rows)
    }

    pub fn read(
        &self,
        format: &str,
        content: &[u8],
    ) -> laravel::Result<(Vec<String>, Vec<Vec<Cell>>)> {
        (self.read)(format, content)
    }
}

pub(crate) struct Installed(pub Option<Spreadsheets>);

pub(crate) async fn installed() -> laravel::Result<Option<Spreadsheets>> {
    Ok(laravel::resolve::<Installed>().await?.0.clone())
}

const FORMULA_STARTS: [char; 7] = ['=', '+', '-', '@', '\t', '\r', '\''];

fn content_type(format: &str) -> Option<&'static str> {
    match format {
        "csv" => Some("text/csv; charset=utf-8"),
        "xlsx" => Some("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
        _ => None,
    }
}

pub(crate) fn defused(text: String, format: &str) -> String {
    if format != "csv" || !text.starts_with(FORMULA_STARTS) {
        return text;
    }

    format!("'{text}")
}

pub(crate) fn export_cell(value: Value, format: &str) -> Cell {
    match value {
        Value::Null => Cell::Empty,
        Value::String(text) => Cell::Text(defused(text, format)),
        Value::Bool(flag) => Cell::Text(flag.to_string()),
        Value::Number(number) => {
            if let Some(integer) = number.as_i64() {
                return Cell::Integer(integer);
            }
            if let Some(integer) = number.as_u64() {
                return Cell::Integer(integer as i64);
            }

            Cell::Text(defused(number.to_string(), format))
        }
        other => Cell::Text(defused(other.to_string(), format)),
    }
}

pub(crate) async fn export_url(key: &str) -> laravel::Result<Value> {
    if installed().await?.is_none() {
        return Ok(Value::Null);
    }

    Ok(Value::String(format!(
        "{}/resources/{key}/export",
        crate::panel_path()
    )))
}

#[derive(Deserialize)]
pub(crate) struct ExportParams {
    key: String,
    format: String,
}

pub(crate) async fn export<U: Authenticatable>(
    auth: Auth<U>,
    resources: Inject<Registry<U>>,
    Params(params): Params<ExportParams>,
    request: Request,
) -> laravel::Result<Response> {
    let user = crate::pages::signed_in(&auth).await?;
    let Some(resource) = resources.find(&params.key) else {
        laravel::abort!(404);
    };
    let Some(sheets) = installed().await? else {
        laravel::abort!(404);
    };
    let Some(content_type) = content_type(&params.format) else {
        laravel::abort!(404);
    };
    let query: HashMap<String, String> = crate::pages::query_params(&request);
    let search = query.get("search").cloned().unwrap_or_default();
    let (headers, rows) = resource
        .export_rows(&user, &search, &query, &params.format)
        .await?;
    let body = sheets.write(&params.format, &headers, &rows)?;
    let disposition = format!(
        "attachment; filename=\"{}.{}\"",
        resource.key(),
        params.format
    );

    Ok((
        [
            (header::CONTENT_TYPE, content_type.to_owned()),
            (header::CONTENT_DISPOSITION, disposition),
        ],
        body,
    )
        .into_response())
}

const IMPORT_MAX_BYTES: u64 = 5 * 1024 * 1024;
pub(crate) const IMPORT_MAX_ROWS: usize = 1000;
const IMPORT_MAX_PROBLEMS: usize = 20;

#[derive(Debug)]
pub(crate) struct Rejected(pub Vec<String>);

impl std::fmt::Display for Rejected {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("panel: import rejected")
    }
}

impl std::error::Error for Rejected {}

#[derive(Deserialize)]
pub(crate) struct ImportParams {
    key: String,
}

#[laravel::input]
#[validate(anyone)]
pub(crate) struct ImportForm {
    file: Option<UploadedFile>,
}

pub(crate) async fn import<U: Authenticatable>(
    auth: Auth<U>,
    resources: Inject<Registry<U>>,
    Params(params): Params<ImportParams>,
    Valid(form): Valid<ImportForm>,
) -> laravel::Result<Redirect> {
    let user = crate::pages::signed_in(&auth).await?;
    let Some(resource) = resources.find(&params.key) else {
        laravel::abort!(404);
    };
    let Some(sheets) = installed().await? else {
        laravel::abort!(404);
    };
    if !resource.navigable(&user).await? {
        laravel::abort!(403);
    }
    let (format, content) = imported_file(form.file)
        .await
        .map_err(|problem| failure(vec![problem]))?;
    let Ok((headers, rows)) = sheets.read(format, &content) else {
        return Err(failure(vec!["The file could not be read.".to_owned()]));
    };
    let imported = resource
        .import_rows(&user, headers, rows, format)
        .await?
        .map_err(failure)?;
    let name = match imported {
        1 => resource.singular_label(),
        _ => resource.label(),
    };
    laravel::inertia::flash(
        "toast",
        format!("Imported {imported} {}.", name.to_lowercase()),
    )?;

    Ok(Redirect::to(format!(
        "{}/resources/{}",
        crate::panel_path(),
        params.key
    )))
}

async fn imported_file(file: Option<UploadedFile>) -> Result<(&'static str, Vec<u8>), String> {
    let Some(file) = file else {
        return Err("The file field is required.".to_owned());
    };
    if file.size() > IMPORT_MAX_BYTES {
        return Err(format!(
            "The file field must not be greater than {} kilobytes.",
            IMPORT_MAX_BYTES / 1024
        ));
    }
    let Ok(content) = file.bytes().await else {
        return Err("The file could not be read.".to_owned());
    };
    let content = content.to_vec();
    if content.starts_with(b"PK\x03\x04") {
        return Ok(("xlsx", content));
    }
    if std::str::from_utf8(&content).is_err() {
        return Err("The file field must be a file of type: csv, xlsx.".to_owned());
    }

    Ok(("csv", content))
}

fn failure(problems: Vec<String>) -> laravel::Error {
    InvalidInput::new()
        .with("import", problems.join("\n"))
        .into()
}

pub(crate) fn capped(mut problems: Vec<String>) -> Vec<String> {
    if problems.len() <= IMPORT_MAX_PROBLEMS {
        return problems;
    }
    let hidden = problems.len() - IMPORT_MAX_PROBLEMS;
    problems.truncate(IMPORT_MAX_PROBLEMS);
    problems.push(format!("…and {hidden} more."));

    problems
}

pub(crate) fn blank_row(cells: &[Cell]) -> bool {
    cells.iter().all(|cell| match cell {
        Cell::Empty => true,
        Cell::Text(text) => text.trim().is_empty(),
        _ => false,
    })
}

pub(crate) fn unescaped(cell: Cell, format: &str) -> Cell {
    match cell {
        Cell::Text(text) if format == "csv" && text.starts_with('\'') => {
            Cell::Text(text[1..].to_owned())
        }
        other => other,
    }
}

pub(crate) fn import_id(cell: &Cell) -> Result<Option<u64>, ()> {
    if matches!(cell, Cell::Empty) || matches!(cell, Cell::Text(text) if text.is_empty()) {
        return Ok(None);
    }
    match whole_number(cell) {
        Some(id) if id >= 1 => Ok(Some(id as u64)),
        _ => Err(()),
    }
}

pub(crate) const TRANSLATIONS: &str = "translations";

pub(crate) fn import_value(component: &str, cell: Cell) -> Value {
    if matches!(&cell, Cell::Empty) || matches!(&cell, Cell::Text(text) if text.is_empty()) {
        return Value::Null;
    }
    if component == TRANSLATIONS {
        let Cell::Text(text) = cell else {
            return Value::Null;
        };

        return match serde_json::from_str::<Value>(&text) {
            Ok(Value::Object(translations)) => Value::Object(translations),
            _ => Value::String(text),
        };
    }
    let numeric = component == "number" || component == "belongs_to";
    if let Some(number) = whole_number(&cell).filter(|_| numeric) {
        return Value::from(number);
    }
    match cell {
        Cell::DateTime(moment) if component == "date" => {
            Value::String(moment.chars().take(10).collect())
        }
        Cell::DateTime(moment) | Cell::Text(moment) => Value::String(moment),
        Cell::Integer(number) => Value::String(number.to_string()),
        Cell::Number(number) => Value::String(number.to_string()),
        Cell::Empty => Value::Null,
    }
}

fn whole_number(cell: &Cell) -> Option<i64> {
    match cell {
        Cell::Integer(number) => Some(*number),
        Cell::Number(number) => float_whole(*number),
        Cell::Text(text) => {
            let trimmed = text.trim();
            if let Ok(number) = trimmed.parse::<i64>() {
                return Some(number);
            }

            trimmed.parse::<f64>().ok().and_then(float_whole)
        }
        _ => None,
    }
}

fn float_whole(number: f64) -> Option<i64> {
    if !number.is_finite() || number.fract() != 0.0 || number.abs() > 9_007_199_254_740_992.0 {
        return None;
    }

    Some(number as i64)
}

pub(crate) async fn import_url(key: &str, can_create: bool) -> laravel::Result<Value> {
    if !can_create || installed().await?.is_none() {
        return Ok(Value::Null);
    }

    Ok(Value::String(format!(
        "{}/resources/{key}/import",
        crate::panel_path()
    )))
}
