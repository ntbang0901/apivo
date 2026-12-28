//! Filters JSON with JSONPath (RFC 9535).

use std::{borrow::Cow, time::Duration};

use jsonpath_rust::{
    parser::{errors::JsonPathError, model::Segment, model::Selector, parse_json_path},
    query::{js_path_process, queryable::Queryable},
};

use crate::{
    BadExpression, Filtered, Origins, guard,
    json::{self, Node, Value},
};

/// An expression pointing at one place gives that value, otherwise a list. A missing leading `$` is
/// fine.
pub fn filter(text: &str, expression: &str, limit: Duration) -> Result<Filtered, BadExpression> {
    let added = missing_root(expression);
    let rooted = format!("{added}{expression}");
    let query = parse_json_path(&rooted).map_err(|error| {
        let mut bad = explain(&rooted, error);
        bad.at = bad.at.map(|at| at.saturating_sub(added.len()));
        bad
    })?;
    guard::within(limit, || {
        if json::is_deeper_than(text, json::DEEPEST) {
            return Err(BadExpression::too_deep());
        }
        let root = json::parse(text).map_err(|_| {
            BadExpression::new(
                "JSONPath needs exactly one JSON value, and this content is invalid or holds several \
                 concatenated values; filter several values with jq",
            )
        })?;
        let found = js_path_process(&query, &root)
            .map_err(|_| BadExpression::new("this expression does not select any value"))?;
        // Result pieces are all slices of the source, so their addresses give their positions.
        let start = |node: &Node<'_>| node.raw.as_ptr() as usize - text.as_ptr() as usize;
        let is_single = query.segments.iter().all(is_exact);
        if let ([only], true) = (found.as_slice(), is_single) {
            return Ok(Filtered {
                text: only.val.raw.to_owned(),
                count: 1,
                origins: Some(Origins::One(start(only.val))),
            });
        }
        let mut list = String::from("[");
        for (index, result) in found.iter().enumerate() {
            guard::tick();
            if index > 0 {
                list.push_str(",\n");
            }
            list.push_str(result.val.raw);
        }
        list.push(']');
        Ok(Filtered {
            text: list,
            count: found.len(),
            origins: Some(Origins::List(
                found.iter().map(|result| start(result.val)).collect(),
            )),
        })
    })?
}

fn missing_root(expression: &str) -> &'static str {
    match expression.chars().next() {
        Some('.' | '[') => "$",
        Some(first) if first.is_alphabetic() || first == '_' => "$.",
        _ => "",
    }
}

fn is_exact(segment: &Segment) -> bool {
    matches!(
        segment,
        Segment::Selector(Selector::Name(_) | Selector::Index(_))
    )
}

fn explain(expression: &str, error: JsonPathError) -> BadExpression {
    match error {
        JsonPathError::PestError(error) => {
            let column = column_in(&error.to_string());
            let length = expression.chars().count();
            BadExpression {
                message: if column > length {
                    "this expression is incomplete".into()
                } else {
                    "unexpected input from here on in the expression".into()
                },
                at: Some((column - 1).min(length)),
            }
        }
        JsonPathError::MaxNestingDepthExceeded(_) => {
            BadExpression::new("this expression is nested too deeply")
        }
        _ => BadExpression::new("could not understand this expression"),
    }
}

/// The library does not expose the position, but its message always starts with `--> line:column`.
fn column_in(message: &str) -> usize {
    let place = message
        .trim_start()
        .strip_prefix("--> ")
        .unwrap_or_default();
    let place = place.lines().next().unwrap_or_default();
    let column = place.split(':').nth(1).and_then(|text| text.parse().ok());
    column.unwrap_or(1)
}

/// Integers larger than this are no longer exact as floating point numbers.
const EXACT: u64 = 1 << 53;

impl Node<'_> {
    fn made(value: Value<'static>) -> Self {
        Self { raw: "", value }
    }

    fn integer(&self) -> Option<i64> {
        match self.value {
            Value::Number => self.raw.parse().ok(),
            Value::Made(number) => (number.fract() == 0.0).then_some(number as i64),
            _ => None,
        }
    }

    fn number(&self) -> Option<f64> {
        match self.value {
            Value::Number => self.raw.parse().ok(),
            Value::Made(number) => Some(number),
            _ => None,
        }
    }
}

impl PartialEq for Node<'_> {
    fn eq(&self, other: &Self) -> bool {
        match (&self.value, &other.value) {
            (Value::Null, Value::Null) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Number | Value::Made(_), Value::Number | Value::Made(_)) => {
                match (self.integer(), other.integer()) {
                    (Some(a), Some(b)) => a == b,
                    _ => self.number() == other.number(),
                }
            }
            (Value::Text(a), Value::Text(b)) => a == b,
            (Value::List(a), Value::List(b)) => a == b,
            (Value::Object(a), Value::Object(b)) => {
                a.len() == b.len()
                    && a.iter().all(|(key, value)| {
                        b.iter().any(|(name, other)| key == name && value == other)
                    })
            }
            _ => false,
        }
    }
}

impl From<&str> for Node<'_> {
    fn from(text: &str) -> Self {
        text.to_owned().into()
    }
}

impl From<String> for Node<'_> {
    fn from(text: String) -> Self {
        Self::made(Value::Text(Cow::Owned(text)))
    }
}

impl From<bool> for Node<'_> {
    fn from(value: bool) -> Self {
        Self::made(Value::Bool(value))
    }
}

impl From<i64> for Node<'_> {
    fn from(value: i64) -> Self {
        (value as f64).into()
    }
}

impl From<f64> for Node<'_> {
    fn from(value: f64) -> Self {
        Self::made(Value::Made(value))
    }
}

impl<'a> From<Vec<Node<'a>>> for Node<'a> {
    fn from(items: Vec<Node<'a>>) -> Self {
        Self {
            raw: "",
            value: Value::List(items),
        }
    }
}

/// Every traversal step of the library goes through here, so this is also where time is checked.
impl Queryable for Node<'_> {
    fn get(&self, key: &str) -> Option<&Self> {
        guard::tick();
        match &self.value {
            // With duplicate keys the last one wins, as when read with JavaScript.
            Value::Object(fields) => {
                let mut fields = fields.iter().rev();
                fields.find(|(name, _)| name == key).map(|(_, value)| value)
            }
            _ => None,
        }
    }

    fn as_array(&self) -> Option<&Vec<Self>> {
        guard::tick();
        match &self.value {
            Value::List(items) => Some(items),
            _ => None,
        }
    }

    fn as_object(&self) -> Option<Vec<(&str, &Self)>> {
        guard::tick();
        match &self.value {
            Value::Object(fields) => {
                Some(fields.iter().map(|(key, value)| (&**key, value)).collect())
            }
            _ => None,
        }
    }

    fn as_str(&self) -> Option<&str> {
        match &self.value {
            Value::Text(text) => Some(text),
            _ => None,
        }
    }

    // The library turns every number into floating point before comparing. Integers that are too large are
    // hidden here so that it compares them with `==` above, exact to the last digit.
    fn as_i64(&self) -> Option<i64> {
        self.integer().filter(|value| value.unsigned_abs() < EXACT)
    }

    fn as_f64(&self) -> Option<f64> {
        self.number().filter(|value| {
            value.abs() < EXACT as f64 || (value.fract() == 0.0 && self.integer().is_none())
        })
    }

    fn as_bool(&self) -> Option<bool> {
        match self.value {
            Value::Bool(value) => Some(value),
            _ => None,
        }
    }

    fn null() -> Self {
        Self::default()
    }
}
