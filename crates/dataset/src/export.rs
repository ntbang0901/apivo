//! Write rows as CSV, JSON, NDJSON or `INSERT` statements.

use std::{
    fs::File,
    io::{BufWriter, Write},
    path::Path,
};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::{Cell, Column, Sink, Trouble, sql::quote_name};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(rename = "DatasetFormat")]
pub enum Format {
    Csv,
    Json,
    Ndjson,
    Sql,
}

impl Format {
    /// Format by file extension, CSV for an unknown one.
    pub fn of(path: &Path) -> Self {
        let end = path.extension().unwrap_or_default().to_string_lossy();
        match end.to_lowercase().as_str() {
            "json" => Self::Json,
            "ndjson" | "jsonl" => Self::Ndjson,
            "sql" => Self::Sql,
            _ => Self::Csv,
        }
    }
}

pub struct Exporter {
    out: BufWriter<File>,
    format: Format,
    /// Table name of the `INSERT` statements.
    table: String,
    columns: Vec<String>,
    rows: u64,
}

pub fn export(path: &Path, format: Format, table: &str) -> Result<Exporter, Trouble> {
    let out = File::create(path).map_err(|error| unwritten(&error))?;
    Ok(Exporter {
        out: BufWriter::new(out),
        format,
        table: table.to_owned(),
        columns: vec![],
        rows: 0,
    })
}

fn unwritten(error: &std::io::Error) -> Trouble {
    Trouble::file(format!("could not write the file: {error}"))
}

/// A cell is quoted when it has a comma, a quote, a line break or leading or trailing space. An empty string is written as `""`
/// to differ from `NULL`.
fn csv_field(cell: &Cell) -> String {
    if *cell == Cell::Null {
        return String::new();
    }
    let text = cell.to_text();
    let plain = !text.is_empty()
        && !text.contains([',', '"', '\n', '\r'])
        && text.trim().len() == text.len();
    if plain {
        text
    } else {
        format!("\"{}\"", text.replace('"', "\"\""))
    }
}

fn sql_value(cell: &Cell) -> String {
    match cell {
        Cell::Null => "NULL".into(),
        Cell::Bool(value) => value.to_string().to_uppercase(),
        Cell::Int(value) => value.to_string(),
        Cell::Real(value) => value.to_string(),
        Cell::Text(value) => format!("'{}'", value.replace('\'', "''")),
        Cell::Bytes(value) => {
            let hex: String = value.iter().map(|byte| format!("{byte:02x}")).collect();
            format!("X'{hex}'")
        }
    }
}

impl Exporter {
    fn object(&self, cells: &[Cell]) -> String {
        let values = cells
            .iter()
            .map(Cell::to_json)
            .chain(std::iter::repeat(Value::Null));
        let map: Map<String, Value> = self.columns.iter().cloned().zip(values).collect();
        Value::Object(map).to_string()
    }

    fn line(&mut self, cells: &[Cell]) -> std::io::Result<()> {
        match self.format {
            Format::Csv => {
                if self.rows == 0 {
                    self.header()?;
                }
                let fields: Vec<String> = (0..self.columns.len())
                    .map(|at| csv_field(cells.get(at).unwrap_or(&Cell::Null)))
                    .collect();
                write!(self.out, "{}\r\n", fields.join(","))
            }
            Format::Json => {
                let lead = if self.rows == 0 { "[\n  " } else { ",\n  " };
                write!(self.out, "{lead}{}", self.object(cells))
            }
            Format::Ndjson => writeln!(self.out, "{}", self.object(cells)),
            Format::Sql => {
                let names: Vec<String> = self.columns.iter().map(|name| quote_name(name)).collect();
                let values: Vec<String> = (0..self.columns.len())
                    .map(|at| sql_value(cells.get(at).unwrap_or(&Cell::Null)))
                    .collect();
                writeln!(
                    self.out,
                    "INSERT INTO {} ({}) VALUES ({});",
                    quote_name(&self.table),
                    names.join(", "),
                    values.join(", ")
                )
            }
        }
    }

    /// A leading BOM so that Excel reads non-ASCII text correctly.
    fn header(&mut self) -> std::io::Result<()> {
        let names: Vec<String> = self
            .columns
            .iter()
            .map(|name| csv_field(&Cell::Text(name.clone())))
            .collect();
        write!(self.out, "\u{feff}{}\r\n", names.join(","))
    }

    /// Rows written.
    pub fn finish(mut self) -> Result<u64, Trouble> {
        let ending = || -> std::io::Result<()> {
            match self.format {
                Format::Csv if self.rows == 0 => self.header()?,
                Format::Json if self.rows == 0 => writeln!(self.out, "[]")?,
                Format::Json => writeln!(self.out, "\n]")?,
                _ => {}
            }
            self.out.flush()
        };
        let mut ending = ending;
        ending().map_err(|error| unwritten(&error))?;
        Ok(self.rows)
    }
}

impl Sink for Exporter {
    fn column(&mut self, column: Column) -> Result<(), Trouble> {
        self.columns.push(column.name);
        Ok(())
    }

    fn row(&mut self, cells: Vec<Cell>) -> Result<bool, Trouble> {
        self.line(&cells).map_err(|error| unwritten(&error))?;
        self.rows += 1;
        Ok(true)
    }
}
