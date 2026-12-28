use base64::{Engine, engine::general_purpose::STANDARD};
use rusqlite::types::{Assign, ToSql, ValueRef};
use serde::{Serialize, Serializer};
use serde_json::Value;

/// JavaScript only keeps integers exact within this range.
const SAFE: i64 = 1 << 53;

#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Null,
    Bool(bool),
    Int(i64),
    Real(f64),
    Text(String),
    Bytes(Vec<u8>),
}

impl Cell {
    /// Integers beyond ±2^53 become text and bytes become base64, so they cross into JavaScript intact.
    pub fn to_json(&self) -> Value {
        match self {
            Self::Null => Value::Null,
            Self::Bool(value) => (*value).into(),
            Self::Int(value) if value.unsigned_abs() <= SAFE as u64 => (*value).into(),
            Self::Int(value) => value.to_string().into(),
            Self::Real(value) => serde_json::Number::from_f64(*value)
                .map_or_else(|| value.to_string().into(), Value::Number),
            Self::Text(value) => value.as_str().into(),
            Self::Bytes(value) => STANDARD.encode(value).into(),
        }
    }

    /// What the user sees in a table cell. `NULL` is an empty string.
    pub fn to_text(&self) -> String {
        match self {
            Self::Null => String::new(),
            Self::Text(value) => value.clone(),
            Self::Int(value) => value.to_string(),
            // In a numeric column holding both `10` and `10.5`, `10` still shows and exports as `10`, not `10.0`.
            Self::Real(value) if value.fract() == 0.0 && value.abs() <= SAFE as f64 => {
                format!("{value:.0}")
            }
            other => match other.to_json() {
                Value::String(text) => text,
                value => value.to_string(),
            },
        }
    }

    pub(crate) fn of(value: ValueRef<'_>) -> Self {
        match value {
            ValueRef::Null => Self::Null,
            ValueRef::Integer(value) => Self::Int(value),
            ValueRef::Real(value) => Self::Real(value),
            ValueRef::Text(value) => Self::Text(String::from_utf8_lossy(value).into_owned()),
            ValueRef::Blob(value) => Self::Bytes(value.to_vec()),
        }
    }
}

impl ToSql for Cell {
    fn to_sql(&self, to: Assign<'_>) -> rusqlite::Result<()> {
        match self {
            Self::Null => ValueRef::Null,
            Self::Bool(value) => ValueRef::Integer(i64::from(*value)),
            Self::Int(value) => ValueRef::Integer(*value),
            Self::Real(value) => ValueRef::Real(*value),
            Self::Text(value) => ValueRef::Text(value.as_bytes()),
            Self::Bytes(value) => ValueRef::Blob(value),
        }
        .to_sql(to)
    }
}
impl Serialize for Cell {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.to_json().serialize(serializer)
    }
}
