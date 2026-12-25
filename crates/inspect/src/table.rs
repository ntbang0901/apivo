//! Nội dung có dạng bảng: JSON là danh sách các object, hoặc CSV.

use std::{borrow::Cow, cmp::Ordering, sync::Arc};

use crate::{
    csv,
    json::{self, Node, Value},
};

/// Bảng nhớ vị trí của từng ô trong bản gốc thay vì chép chữ ra.
#[derive(Clone, Debug)]
pub struct Table {
    text: Arc<str>,
    pub columns: Vec<String>,
    /// Hết dòng này tới dòng khác.
    cells: Vec<Cell>,
}

#[derive(Clone, Copy, Debug)]
struct Cell {
    from: u32,
    to: u32,
    form: Form,
}

/// Cách đoạn chữ của ô được viết trong bản gốc.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Form {
    Missing,
    /// Số, `true`, `false`, `null` trong JSON.
    Word,
    /// Object hoặc danh sách trong JSON.
    Nested,
    /// Chuỗi JSON, còn dấu nháy.
    Quoted,
    /// Ô CSV.
    Plain,
    /// Ô CSV có dấu nháy viết đôi.
    Doubled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellKind {
    /// Dòng này không có trường đó.
    Missing,
    Word,
    Text,
    Nested,
}

/// Nhiều hơn mức này thì mỗi khóa là một dữ liệu chứ không phải là một cột.
const MOST_COLUMNS: usize = 500;
const MOST_CELLS: usize = 40_000_000;

/// Các dòng của bảng: gốc là danh sách object, hoặc là object chứa đúng một danh sách như vậy.
fn rows_in<'n, 'a>(root: &'n Node<'a>) -> Option<&'n [Node<'a>]> {
    let rows = |node: &'n Node<'a>| match &node.value {
        Value::List(items) if !items.is_empty() => items
            .iter()
            .all(|item| matches!(item.value, Value::Object(_)))
            .then_some(items.as_slice()),
        _ => None,
    };
    match &root.value {
        Value::Object(fields) => {
            let mut found = fields.iter().filter_map(|(_, value)| rows(value));
            found.next().filter(|_| found.next().is_none())
        }
        _ => rows(root),
    }
}

impl Table {
    /// `None` khi nội dung không có dạng bảng.
    pub fn from_json(text: Arc<str>) -> Option<Self> {
        let root = json::parse(&text).ok()?;
        let rows = rows_in(&root)?;
        let mut columns: Vec<String> = vec![];
        let mut places = std::collections::HashMap::<&str, usize>::new();
        for row in rows {
            let Value::Object(fields) = &row.value else {
                continue;
            };
            for (name, _) in fields {
                if !places.contains_key(&**name) {
                    places.insert(name, columns.len());
                    columns.push(name.to_string());
                }
            }
            if columns.len() > MOST_COLUMNS {
                return None;
            }
        }
        let size = rows.len() * columns.len();
        if size == 0 || size > MOST_CELLS || text.len() > u32::MAX as usize {
            return None;
        }
        let missing = Cell {
            from: 0,
            to: 0,
            form: Form::Missing,
        };
        let mut cells = vec![missing; size];
        for (line, row) in cells.chunks_mut(columns.len()).zip(rows) {
            let Value::Object(fields) = &row.value else {
                continue;
            };
            for (name, node) in fields {
                let from = node.raw.as_ptr() as usize - text.as_ptr() as usize;
                line[places[&**name]] = Cell {
                    from: from as u32,
                    to: (from + node.raw.len()) as u32,
                    form: match node.value {
                        Value::List(_) | Value::Object(_) => Form::Nested,
                        Value::Text(_) => Form::Quoted,
                        _ => Form::Word,
                    },
                };
            }
        }
        drop(root);
        Some(Self {
            text,
            columns,
            cells,
        })
    }

    /// Dòng đầu là tên các cột. Cột dư ra ở những dòng sau có tên trống.
    pub fn from_csv(text: Arc<str>) -> Option<Self> {
        if text.len() > u32::MAX as usize {
            return None;
        }
        let separator = csv::separator(&text);
        let mut rows = csv::rows(&text, separator);
        let form = |escaped| {
            if escaped { Form::Doubled } else { Form::Plain }
        };
        let cell = |field: &csv::Field| Cell {
            from: field.range.start as u32,
            to: field.range.end as u32,
            form: form(field.escaped),
        };
        let head: Vec<Cell> = rows.next()?.iter().map(cell).collect();
        let body: Vec<Vec<Cell>> = rows.map(|row| row.iter().map(cell).collect()).collect();
        let width = body.iter().map(Vec::len).max().unwrap_or(0).max(head.len());
        if width > MOST_COLUMNS || width * body.len() > MOST_CELLS {
            return None;
        }
        let missing = Cell {
            from: 0,
            to: 0,
            form: Form::Missing,
        };
        let mut cells = Vec::with_capacity(width * body.len());
        for row in &body {
            cells.extend_from_slice(row);
            cells.resize(cells.len() + width - row.len(), missing);
        }
        let mut columns: Vec<String> = head
            .iter()
            .map(|cell| read(&text, cell).into_owned())
            .collect();
        columns.resize(width, String::new());
        Some(Self {
            text,
            columns,
            cells,
        })
    }

    pub fn len(&self) -> usize {
        self.cells.len() / self.columns.len().max(1)
    }

    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    fn at(&self, row: usize, column: usize) -> &Cell {
        &self.cells[row * self.columns.len() + column]
    }

    pub fn cell(&self, row: usize, column: usize) -> (CellKind, Cow<'_, str>) {
        let cell = self.at(row, column);
        let kind = match cell.form {
            Form::Missing => CellKind::Missing,
            Form::Word => CellKind::Word,
            Form::Nested => CellKind::Nested,
            Form::Quoted | Form::Plain | Form::Doubled => CellKind::Text,
        };
        (kind, read(&self.text, cell))
    }

    /// Số thứ tự của các dòng có chứa `filter`, xếp theo cột đã chọn. Ô trống luôn đứng cuối.
    pub fn order(&self, sort: Option<(usize, bool)>, filter: &str) -> Vec<u32> {
        let wanted = filter.trim().to_lowercase();
        let matches = |row: &u32| {
            wanted.is_empty()
                || (0..self.columns.len()).any(|column| {
                    let (_, text) = self.cell(*row as usize, column);
                    text.contains(&wanted) || text.to_lowercase().contains(&wanted)
                })
        };
        let rows: Vec<u32> = (0..self.len() as u32).filter(matches).collect();
        let Some((column, descending)) = sort.filter(|(column, _)| *column < self.columns.len())
        else {
            return rows;
        };
        let mut keyed: Vec<(Key, u32)> = rows
            .into_iter()
            .map(|row| (self.key(row as usize, column), row))
            .collect();
        keyed.sort_by(|(a, _), (b, _)| match (a, b) {
            (Key::Empty, _) | (_, Key::Empty) => a.compare(b),
            _ if descending => b.compare(a),
            _ => a.compare(b),
        });
        keyed.into_iter().map(|(_, row)| row).collect()
    }

    fn key(&self, row: usize, column: usize) -> Key {
        let (kind, text) = self.cell(row, column);
        let is_empty = kind == CellKind::Missing || text.is_empty();
        if is_empty || (kind == CellKind::Word && text == "null") {
            return Key::Empty;
        }
        // Chuỗi "10" trong JSON là chữ, còn trong CSV thì mọi thứ đều viết như nhau.
        let is_number = self.at(row, column).form != Form::Quoted;
        match text.parse::<f64>() {
            Ok(number) if is_number && number.is_finite() => Key::Number(number),
            _ => Key::Text(text.to_lowercase()),
        }
    }
}

fn read<'a>(text: &'a str, cell: &Cell) -> Cow<'a, str> {
    let raw = &text[cell.from as usize..cell.to as usize];
    match cell.form {
        Form::Quoted => json::unquote(raw).unwrap_or(Cow::Borrowed(raw)),
        Form::Doubled => Cow::Owned(raw.replace("\"\"", "\"")),
        _ => Cow::Borrowed(raw),
    }
}

/// Số đứng trước chữ, trống đứng cuối.
enum Key {
    Number(f64),
    Text(String),
    Empty,
}

impl Key {
    fn compare(&self, other: &Self) -> Ordering {
        let rank = |key: &Self| match key {
            Self::Number(_) => 0,
            Self::Text(_) => 1,
            Self::Empty => 2,
        };
        match (self, other) {
            (Self::Number(a), Self::Number(b)) => a.total_cmp(b),
            (Self::Text(a), Self::Text(b)) => a.cmp(b),
            _ => rank(self).cmp(&rank(other)),
        }
    }
}
