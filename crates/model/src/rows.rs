use std::path::Path;

use s1post_core::Scope;
use serde::de::IgnoredAny;
use serde_json::{Map, Number, Value};

use crate::{
    ModelError, json,
    text::{decode, is_space},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowFormat {
    Csv,
    Json,
}

impl RowFormat {
    /// Judged by content, because old files may carry the wrong extension.
    pub fn guess(path: &Path, text: &[u8]) -> Self {
        let text = text.strip_prefix("\u{feff}".as_bytes()).unwrap_or(text);
        let is_csv = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("csv"));
        let is_json = || serde_json::from_slice::<IgnoredAny>(text).is_ok();
        match text.trim_ascii_start().first() {
            // The first cell of a CSV file may start like that too.
            Some(b'[' | b'{') if !is_csv || is_json() => Self::Json,
            _ => Self::Csv,
        }
    }
}

/// Reads the data file for iterations, one element per row.
///
/// An empty file, or one with only the header row, gives an empty list.
pub fn parse_rows(text: &[u8], format: RowFormat) -> Result<Vec<Scope>, ModelError> {
    let text = decode(text)?;
    match format {
        RowFormat::Csv => read_csv(&text, Cell::value),
        RowFormat::Json if text.trim().is_empty() => Ok(vec![]),
        RowFormat::Json => read_json(&json::parse(&text)?),
    }
}

/// Numbers of the CSV rows whose cell count differs from the column count, usually a cell with a comma and no
/// quotes. [`parse_rows`] still reads them: extra cells are dropped, and missing cells set no variable.
pub fn uneven_lines(text: &[u8]) -> Result<Vec<usize>, ModelError> {
    let text = decode(text)?;
    let mut lines = CsvReader {
        rest: &text,
        line: 1,
    };
    let width = lines.next_row()?.map_or(0, |header| header.len());
    let mut uneven = vec![];
    loop {
        let line = lines.line;
        let Some(cells) = lines.next_row()? else {
            return Ok(uneven);
        };
        if cells.len() != width {
            uneven.push(line);
        }
    }
}

fn read_json(value: &Value) -> Result<Vec<Scope>, ModelError> {
    let Value::Array(items) = value else {
        return Err(ModelError::Shape(
            "a JSON data file must be an array of objects".into(),
        ));
    };
    let row = |(at, item): (usize, &Value)| match item {
        Value::Object(map) => Ok(to_scope(map.clone())),
        _ => Err(ModelError::Shape(format!(
            "JSON data file: element {} is not an object",
            at + 1
        ))),
    };
    items.iter().enumerate().map(row).collect()
}

fn to_scope(row: Map<String, Value>) -> Scope {
    row.into_iter().collect()
}

/// Reads CSV keeping every cell as written, for callers that treat data as strings, like the mock server.
pub fn parse_csv_text(text: &[u8]) -> Result<Vec<Scope>, ModelError> {
    read_csv(&decode(text)?, |cell| Value::String(cell.text))
}

/// The reading rules: trim whitespace around cells, unquoted numbers become numbers, quoted cells are always
/// text, `true` and `false` stay text, and a blank line is still a data row.
fn read_csv(text: &str, value: fn(Cell) -> Value) -> Result<Vec<Scope>, ModelError> {
    let mut lines = CsvReader {
        rest: text,
        line: 1,
    };
    let Some(header) = lines.next_row()? else {
        return Ok(vec![]);
    };
    let mut rows = vec![];
    while let Some(cells) = lines.next_row()? {
        let mut row = Map::new();
        for (name, cell) in header.iter().zip(cells) {
            row.insert(name.text.clone(), value(cell));
        }
        rows.push(to_scope(row));
    }
    Ok(rows)
}

struct Cell {
    text: String,
    quoted: bool,
}

impl Cell {
    fn value(self) -> Value {
        match number(&self.text) {
            Some(number) if !self.quoted => Value::Number(number),
            _ => Value::String(self.text),
        }
    }
}

fn is_end(c: char) -> bool {
    matches!(c, ',' | '\r' | '\n')
}

struct CsvReader<'a> {
    rest: &'a str,
    line: usize,
}

impl CsvReader<'_> {
    fn next_row(&mut self) -> Result<Option<Vec<Cell>>, ModelError> {
        // A last line with only whitespace is not a data row.
        if self.rest.chars().all(|c| is_space(c) && !is_end(c)) {
            return Ok(None);
        }
        let mut cells = vec![];
        loop {
            cells.push(self.next_cell()?);
            let end = self.rest.chars().next();
            self.rest = match end {
                Some('\r') if self.rest.starts_with("\r\n") => &self.rest[2..],
                Some(_) => &self.rest[1..],
                None => "",
            };
            if end != Some(',') {
                self.line += 1;
                return Ok(Some(cells));
            }
        }
    }

    /// Reads one cell, stopping right before a comma, a line break or the end of the file.
    fn next_cell(&mut self) -> Result<Cell, ModelError> {
        let line = self.line;
        let error = |reason| ModelError::Shape(format!("CSV file, line {line}: {reason}"));
        let start = self.rest.trim_start_matches(|c| is_space(c) && !is_end(c));
        let Some(mut quoted) = start.strip_prefix('"') else {
            let end = self.rest.find(is_end).unwrap_or(self.rest.len());
            let (text, rest) = self.rest.split_at(end);
            self.rest = rest;
            return Ok(Cell {
                text: text.trim_matches(is_space).to_owned(),
                quoted: false,
            });
        };
        let mut text = String::new();
        loop {
            let (part, rest) = quoted
                .split_once('"')
                .ok_or_else(|| error("missing closing quote"))?;
            text.push_str(part);
            match rest.strip_prefix('"') {
                Some(rest) => {
                    text.push('"');
                    quoted = rest;
                }
                None => {
                    self.rest = rest.trim_start_matches(|c| is_space(c) && !is_end(c));
                    break;
                }
            }
        }
        if !self.rest.is_empty() && !self.rest.starts_with(is_end) {
            return Err(error("unexpected text after the closing quote"));
        }
        self.line += text.matches('\n').count();
        Ok(Cell { text, quoted: true })
    }
}

/// Decimal numbers as JavaScript writes them. Integers longer than 64 bits stay text, because turning them
/// into numbers loses the last digits.
fn number(text: &str) -> Option<Number> {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    // Block the words Rust reads as numbers, such as `inf` and `nan`.
    if !digits.starts_with(|c: char| c.is_ascii_digit() || c == '.') {
        return None;
    }
    let plain = text.strip_prefix('+').unwrap_or(text);
    if let Ok(whole) = plain.parse::<i64>() {
        return Some(whole.into());
    }
    if let Ok(whole) = plain.parse::<u64>() {
        return Some(whole.into());
    }
    if digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let float: f64 = text.parse().ok()?;
    json::whole(float).map_or_else(|| Number::from_f64(float), |whole| Some(whole.into()))
}
