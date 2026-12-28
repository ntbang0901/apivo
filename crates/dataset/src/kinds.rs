//! The kind of a column, inferred from all its cells.

use s1post_store::{ColumnKind, ReadOptions};

use crate::Cell;

/// Read a text cell as a number, except text that would lose information as one: `007`, phone numbers
/// like `0912…` or `+84…`, codes longer than 15 digits.
pub(crate) fn number(text: &str) -> Option<Cell> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    if !digits.starts_with(|first: char| first.is_ascii_digit()) || keeps_text(text) {
        return None;
    }
    if let Ok(value) = text.parse::<i64>() {
        return Some(Cell::Int(value));
    }
    if digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let value = text.parse::<f64>().ok()?;
    value.is_finite().then_some(Cell::Real(value))
}

fn keeps_text(text: &str) -> bool {
    let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
    let mut bytes = digits.bytes();
    let leading_zero =
        bytes.next() == Some(b'0') && bytes.next().is_some_and(|b| b.is_ascii_digit());
    let numeric = !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit());
    let long = digits.bytes().take_while(u8::is_ascii_digit).count() > 15;
    (leading_zero || long || (text.starts_with('+') && numeric))
        && digits.starts_with(|c: char| c.is_ascii_digit())
}

/// A cell of a forced column. What cannot be read as that kind is NULL, not 0 or false.
pub(crate) fn forced(cell: Cell, kind: ColumnKind) -> Cell {
    match (kind, cell) {
        (ColumnKind::Number, Cell::Text(text)) => match text.parse::<i64>() {
            Ok(value) => Cell::Int(value),
            Err(_) => (text.parse::<f64>().ok().filter(|value| value.is_finite()))
                .map_or(Cell::Null, Cell::Real),
        },
        (ColumnKind::Number, Cell::Bool(value)) => Cell::Int(value.into()),
        (ColumnKind::Boolean, Cell::Text(text)) => (boolean(&text))
            .or(match text.as_str() {
                "1" => Some(true),
                "0" => Some(false),
                _ => None,
            })
            .map_or(Cell::Null, Cell::Bool),
        (ColumnKind::Boolean, Cell::Int(value @ (0 | 1))) => Cell::Bool(value == 1),
        (ColumnKind::Boolean, Cell::Real(value)) if value == 0.0 || value == 1.0 => {
            Cell::Bool(value == 1.0)
        }
        (ColumnKind::Boolean, Cell::Int(_) | Cell::Real(_)) => Cell::Null,
        (ColumnKind::Text, Cell::Bool(value)) => Cell::Text(value.to_string()),
        (ColumnKind::Text, Cell::Int(value)) => Cell::Text(value.to_string()),
        (ColumnKind::Text, Cell::Real(value)) => {
            Cell::Text(serde_json::Value::from(value).to_string())
        }
        (_, cell) => cell,
    }
}

/// The kind the user forced on column `name`, ignoring case.
pub(crate) fn chosen(options: &ReadOptions, name: &str) -> Option<ColumnKind> {
    let name = name.to_lowercase();
    (options.columns.iter())
        .find(|(one, _)| one.to_lowercase() == name)
        .map(|(_, kind)| *kind)
}

/// Text the user typed or a variable's value: if it looks like a number it compares as one.
pub fn cell_of_text(text: &str) -> Cell {
    number(text).unwrap_or_else(|| Cell::Text(text.to_owned()))
}

/// A query parameter: text, number, boolean or `null`; anything else becomes JSON text.
pub fn cell_of_json(value: &serde_json::Value) -> Cell {
    match value {
        serde_json::Value::Null => Cell::Null,
        serde_json::Value::Bool(value) => Cell::Bool(*value),
        serde_json::Value::Number(value) => match value.as_i64() {
            Some(value) => Cell::Int(value),
            None if value.is_u64() => Cell::Text(value.to_string()),
            None => value.as_f64().map_or(Cell::Null, Cell::Real),
        },
        serde_json::Value::String(value) => Cell::Text(value.clone()),
        other => Cell::Text(other.to_string()),
    }
}

pub(crate) fn boolean(text: &str) -> Option<bool> {
    match text {
        _ if text.eq_ignore_ascii_case("true") => Some(true),
        _ if text.eq_ignore_ascii_case("false") => Some(false),
        _ => None,
    }
}

/// What has been seen in a column.
#[derive(Clone, Debug, Default)]
pub(crate) struct Seen {
    integers: bool,
    reals: bool,
    booleans: bool,
    texts: bool,
    pub nested: bool,
}

impl Seen {
    /// Cells that already have a type, from JSON or a spreadsheet.
    pub fn typed(&mut self, cell: &Cell) {
        match cell {
            Cell::Null => {}
            Cell::Bool(_) => self.booleans = true,
            Cell::Int(_) => self.integers = true,
            Cell::Real(_) => self.reals = true,
            Cell::Text(_) | Cell::Bytes(_) => self.texts = true,
        }
    }

    /// CSV text cells. An empty cell says nothing about the kind.
    pub fn written(&mut self, text: &str) {
        if text.is_empty() {
        } else if boolean(text).is_some() {
            self.booleans = true;
        } else {
            match number(text) {
                Some(Cell::Int(_)) => self.integers = true,
                Some(_) => self.reals = true,
                None => self.texts = true,
            }
        }
    }

    pub fn kind(&self) -> &'static str {
        let numbers = self.integers || self.reals;
        if self.nested {
            "json"
        } else if self.texts || (self.booleans && numbers) {
            "text"
        } else if self.booleans {
            "boolean"
        } else if self.reals {
            "number"
        } else if self.integers {
            "integer"
        } else {
            "text"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind_of(cells: &[&str]) -> &'static str {
        let mut seen = Seen::default();
        cells.iter().for_each(|cell| seen.written(cell));
        seen.kind()
    }

    #[test]
    fn a_column_is_a_number_only_when_no_digit_would_be_lost() {
        assert_eq!(kind_of(&["1", "-20", ""]), "integer");
        assert_eq!(kind_of(&["1", "2.5", "1e3", "0.5", "0"]), "number");
        assert_eq!(kind_of(&["true", "FALSE"]), "boolean");
        for lossy in ["007", "0912345678", "+84912", "1234567890123456", "-007"] {
            assert_eq!(kind_of(&["1", lossy]), "text", "{lossy}");
        }
        for word in ["NaN", "inf", " 1", "1,5", "12a", "99999999999999999999"] {
            assert_eq!(kind_of(&[word]), "text", "{word}");
        }
        assert_eq!(kind_of(&["true", "1"]), "text");
        assert_eq!(kind_of(&[""]), "text");
    }
}
