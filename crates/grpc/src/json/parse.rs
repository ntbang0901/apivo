//! Reads JSON with comments into a tree that remembers where each value is, and sees duplicate keys.

use super::ReadError;

#[derive(Debug, PartialEq)]
pub struct Node {
    /// The first byte of the value.
    pub at: usize,
    pub value: Json,
}

#[derive(Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    /// Kept as text, so 64 bit numbers do not lose precision.
    Number(String),
    String(String),
    Array(Vec<Node>),
    /// In written order, with the position of each key. Duplicate keys are rejected while reading.
    Object(Vec<(usize, String, Node)>),
}

/// Anything deeper than this cannot be decoded back as a message.
const DEPTH: usize = 100;

pub fn parse(text: &str) -> Result<Node, ReadError> {
    let mut parser = Parser { text, at: 0 };
    let node = parser.value(0)?;
    parser.skip();
    if parser.at < text.len() {
        return Err(parser.fail(parser.at, "unexpected content after the JSON"));
    }
    Ok(node)
}

pub fn error(text: &str, at: usize, message: impl Into<String>) -> ReadError {
    let before = &text[..text.floor_char_boundary(at)];
    let line = before.matches('\n').count() + 1;
    let column = before
        .rsplit('\n')
        .next()
        .unwrap_or_default()
        .chars()
        .count()
        + 1;
    ReadError {
        line: u32::try_from(line).unwrap_or(u32::MAX),
        column: u32::try_from(column).unwrap_or(u32::MAX),
        text: message.into(),
    }
}

struct Parser<'a> {
    text: &'a str,
    at: usize,
}

impl Parser<'_> {
    fn fail(&self, at: usize, message: impl Into<String>) -> ReadError {
        error(self.text, at, message)
    }

    fn rest(&self) -> &str {
        &self.text[self.at..]
    }

    /// Skips whitespace and comments.
    fn skip(&mut self) {
        loop {
            let rest = self.rest();
            let trimmed = rest.trim_start_matches([' ', '\t', '\r', '\n']);
            let after = if let Some(comment) = trimmed.strip_prefix("//") {
                comment.find('\n').map_or("", |end| &comment[end..])
            } else if let Some(comment) = trimmed.strip_prefix("/*") {
                match comment.find("*/") {
                    Some(end) => &comment[end + 2..],
                    None => "",
                }
            } else {
                trimmed
            };
            let gone = rest.len() - after.len();
            if gone == 0 {
                return;
            }
            self.at += gone;
        }
    }

    fn take(&mut self, expected: char) -> bool {
        self.skip();
        let found = self.rest().starts_with(expected);
        if found {
            self.at += expected.len_utf8();
        }
        found
    }

    fn value(&mut self, depth: usize) -> Result<Node, ReadError> {
        self.skip();
        let at = self.at;
        if depth > DEPTH {
            return Err(self.fail(at, "nested too deeply"));
        }
        let value = match self.rest().chars().next() {
            None => return Err(self.fail(at, "missing value")),
            Some('{') => self.object(depth)?,
            Some('[') => self.array(depth)?,
            Some('"') => Json::String(self.string()?),
            Some(_) => self.word()?,
        };
        Ok(Node { at, value })
    }

    fn object(&mut self, depth: usize) -> Result<Json, ReadError> {
        self.at += 1;
        let mut entries: Vec<(usize, String, Node)> = vec![];
        let mut seen = std::collections::HashSet::new();
        while !self.take('}') {
            if !entries.is_empty() && !self.take(',') {
                return Err(self.fail(self.at, "a , or } is missing"));
            }
            self.skip();
            let at = self.at;
            if !self.rest().starts_with('"') {
                return Err(self.fail(at, "a field name must be in double quotes"));
            }
            let key = self.string()?;
            if !seen.insert(key.clone()) {
                return Err(self.fail(at, format!("the key \"{key}\" is written twice")));
            }
            if !self.take(':') {
                return Err(self.fail(self.at, "missing colon"));
            }
            entries.push((at, key, self.value(depth + 1)?));
        }
        Ok(Json::Object(entries))
    }

    fn array(&mut self, depth: usize) -> Result<Json, ReadError> {
        self.at += 1;
        let mut items = vec![];
        while !self.take(']') {
            if !items.is_empty() && !self.take(',') {
                return Err(self.fail(self.at, "a , or ] is missing"));
            }
            items.push(self.value(depth + 1)?);
        }
        Ok(Json::Array(items))
    }

    fn string(&mut self) -> Result<String, ReadError> {
        let start = self.at;
        let bytes = self.text.as_bytes();
        let mut end = start + 1;
        while end < bytes.len() && bytes[end] != b'"' {
            end += if bytes[end] == b'\\' { 2 } else { 1 };
        }
        if end >= bytes.len() {
            return Err(self.fail(start, "this string is never closed"));
        }
        self.at = end + 1;
        serde_json::from_str(&self.text[start..=end]).map_err(|_| {
            self.fail(
                start,
                "the string has a control character or a wrong escape",
            )
        })
    }

    fn word(&mut self) -> Result<Json, ReadError> {
        let at = self.at;
        let length = self
            .rest()
            .find(|one: char| !(one.is_ascii_alphanumeric() || "+-._".contains(one)))
            .unwrap_or(self.rest().len());
        let word = &self.rest()[..length];
        let value = match word {
            "null" => Json::Null,
            "true" => Json::Bool(true),
            "false" => Json::Bool(false),
            number if serde_json::from_str::<serde_json::Number>(number).is_ok() => {
                Json::Number(number.to_owned())
            }
            _ => return Err(self.fail(at, "this is not a JSON value")),
        };
        self.at += length;
        Ok(value)
    }
}

impl Node {
    /// Converts to `serde_json`, for Google's built-in types.
    pub fn plain(&self) -> serde_json::Value {
        use serde_json::Value;
        match &self.value {
            Json::Null => Value::Null,
            Json::Bool(value) => Value::Bool(*value),
            Json::Number(value) => serde_json::from_str(value).unwrap_or(Value::Null),
            Json::String(value) => Value::String(value.clone()),
            Json::Array(items) => Value::Array(items.iter().map(Node::plain).collect()),
            Json::Object(entries) => Value::Object(
                entries
                    .iter()
                    .map(|(_, key, value)| (key.clone(), value.plain()))
                    .collect(),
            ),
        }
    }
}
