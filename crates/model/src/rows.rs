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
    /// Nhìn nội dung như Newman, vì file cũ có thể mang nhầm đuôi.
    pub fn guess(path: &Path, text: &[u8]) -> Self {
        let text = text.strip_prefix("\u{feff}".as_bytes()).unwrap_or(text);
        let is_csv = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("csv"));
        let is_json = || serde_json::from_slice::<IgnoredAny>(text).is_ok();
        match text.trim_ascii_start().first() {
            // Ô đầu của file CSV cũng có thể bắt đầu như vậy.
            Some(b'[' | b'{') if !is_csv || is_json() => Self::Json,
            _ => Self::Csv,
        }
    }
}

/// Đọc file dữ liệu cho các vòng lặp, mỗi phần tử là một dòng.
///
/// File trống hoặc chỉ có dòng tên cột cho danh sách rỗng.
pub fn parse_rows(text: &[u8], format: RowFormat) -> Result<Vec<Scope>, ModelError> {
    let text = decode(text)?;
    match format {
        RowFormat::Csv => read_csv(&text, Cell::value),
        RowFormat::Json if text.trim().is_empty() => Ok(vec![]),
        RowFormat::Json => read_json(&json::parse(&text)?),
    }
}

/// Số thứ tự của những dòng CSV có số ô khác số cột, thường vì một ô có dấu phẩy mà thiếu nháy.
/// [`parse_rows`] vẫn đọc chúng như Newman: bỏ ô thừa, và không có biến cho ô thiếu.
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
            "file dữ liệu JSON phải là một mảng các object".into(),
        ));
    };
    let row = |(at, item): (usize, &Value)| match item {
        Value::Object(map) => Ok(to_scope(map.clone())),
        _ => Err(ModelError::Shape(format!(
            "file dữ liệu JSON: phần tử thứ {} không phải là object",
            at + 1
        ))),
    };
    items.iter().enumerate().map(row).collect()
}

fn to_scope(row: Map<String, Value>) -> Scope {
    row.into_iter().collect()
}

/// Theo cách Newman đọc: bỏ khoảng trắng quanh ô, ô không có nháy mà là số thì thành số,
/// ô có nháy luôn là chữ, `true` và `false` vẫn là chữ, dòng trống vẫn là một dòng dữ liệu.
/// Đọc CSV giữ nguyên chữ của mọi ô, cho nơi coi dữ liệu là chuỗi như mock.
pub fn parse_csv_text(text: &[u8]) -> Result<Vec<Scope>, ModelError> {
    read_csv(&decode(text)?, |cell| Value::String(cell.text))
}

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
        // Dòng cuối chỉ có khoảng trắng không phải là một dòng dữ liệu.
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

    /// Đọc một ô, dừng ngay trước dấu phẩy, dấu xuống dòng hoặc cuối file.
    fn next_cell(&mut self) -> Result<Cell, ModelError> {
        let line = self.line;
        let error = |reason| ModelError::Shape(format!("file CSV, dòng {line}: {reason}"));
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
                .ok_or_else(|| error("thiếu dấu nháy đóng"))?;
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
            return Err(error("có chữ thừa sau dấu nháy đóng"));
        }
        self.line += text.matches('\n').count();
        Ok(Cell { text, quoted: true })
    }
}

/// Số thập phân viết theo kiểu JavaScript. Số nguyên dài hơn 64 bit thì để nguyên là chữ, vì đổi
/// sang số sẽ mất các chữ số cuối.
fn number(text: &str) -> Option<Number> {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    // Chặn các chữ mà Rust hiểu là số, như `inf`, `nan`.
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
