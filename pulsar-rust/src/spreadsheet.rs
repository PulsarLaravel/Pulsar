use std::collections::HashMap;
use std::sync::Arc;

use laravel::auth::{Auth, Authenticatable};
use laravel::container::Inject;
use laravel::http::{IntoResponse, Response, header};
use laravel::prelude::*;
use serde::Deserialize;
use serde_json::Value;

use crate::resource::Registry;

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
    pub(crate) write: Arc<Writer>,
    pub(crate) read: Arc<Reader>,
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
    let body = (sheets.write)(&params.format, &headers, &rows)?;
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
