use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use spatie_simple_excel::{FileType, Row, SimpleExcelReader, SimpleExcelWriter, Value};

use super::{Cell, Spreadsheets};

static SCRATCH: AtomicU64 = AtomicU64::new(0);

pub fn simple_excel() -> Spreadsheets {
    Spreadsheets::new(write, read)
}

fn file_type(format: &str) -> laravel::Result<FileType> {
    match format {
        "csv" => Ok(FileType::Csv),
        "xlsx" => Ok(FileType::Xlsx),
        _ => Err(laravel::Error::msg(format!(
            "spreadsheet: unknown format {format:?}"
        ))),
    }
}

struct Scratch(PathBuf);

impl Scratch {
    fn new(format: &str) -> Self {
        let count = SCRATCH.fetch_add(1, Ordering::Relaxed);
        let name = format!("panel-spreadsheet-{}-{count}.{format}", std::process::id());

        Self(std::env::temp_dir().join(name))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn write(format: &str, headers: &[String], rows: &[Vec<Cell>]) -> laravel::Result<Vec<u8>> {
    let kind = file_type(format)?;
    let scratch = Scratch::new(format);
    let mut writer = SimpleExcelWriter::create_with_type(&scratch.0, kind)?;
    writer.add_header(headers)?;
    for row in rows {
        writer.add_row(Row::new(row.iter().map(excel_value)))?;
    }
    writer.close()?;

    Ok(std::fs::read(&scratch.0)?)
}

fn read(format: &str, content: &[u8]) -> laravel::Result<(Vec<String>, Vec<Vec<Cell>>)> {
    let kind = file_type(format)?;
    let scratch = Scratch::new(format);
    std::fs::write(&scratch.0, content)?;
    let reader = SimpleExcelReader::create_with_type(&scratch.0, kind)
        .no_header_row()
        .preserve_empty_rows();

    let mut headers = Vec::new();
    let mut rows = Vec::new();
    for (index, row) in reader.get_rows()?.enumerate() {
        let cells: Vec<Cell> = row?.into_values().into_iter().map(cell).collect();
        if index == 0 {
            headers = cells.iter().map(header_text).collect();
            continue;
        }
        rows.push(cells);
    }

    Ok((headers, rows))
}

fn excel_value(cell: &Cell) -> Value {
    match cell {
        Cell::Empty => Value::Empty,
        Cell::Integer(number) => Value::Int(*number),
        Cell::Number(number) => Value::Float(*number),
        Cell::Text(text) | Cell::DateTime(text) => Value::String(text.clone()),
    }
}

fn cell(value: Value) -> Cell {
    match value {
        Value::Empty => Cell::Empty,
        Value::String(text) | Value::Formula(text) | Value::Error(text) => Cell::Text(text),
        Value::Int(number) => Cell::Integer(number),
        Value::Float(number) => Cell::Number(number),
        Value::Bool(flag) => Cell::Text(flag.to_string()),
        Value::DateTime(moment) => Cell::DateTime(moment.format("%Y-%m-%dT%H:%M:%SZ").to_string()),
        Value::Duration(duration) => Cell::Text(duration.to_string()),
    }
}

fn header_text(cell: &Cell) -> String {
    match cell {
        Cell::Empty => String::new(),
        Cell::Integer(number) => number.to_string(),
        Cell::Number(number) => number.to_string(),
        Cell::Text(text) | Cell::DateTime(text) => text.clone(),
    }
}
