use std::borrow::Cow;

use super::lexer::{Kind, Lexer};
use crate::Problem;

/// A JSON value with the exact text that wrote it, so large and decimal numbers are not rounded.
#[derive(Clone, Debug, Default)]
pub struct Node<'a> {
    pub raw: &'a str,
    pub value: Value<'a>,
}

#[derive(Clone, Debug, Default)]
pub enum Value<'a> {
    #[default]
    Null,
    Bool(bool),
    Number,
    /// A number not in the source, produced by a filter expression.
    Made(f64),
    Text(Cow<'a, str>),
    List(Vec<Node<'a>>),
    /// Duplicate keys are both kept.
    Object(Vec<(Cow<'a, str>, Node<'a>)>),
}

/// Nobody writes this by hand, and it overflows the stack when walked recursively.
pub(crate) const DEEPEST: usize = 1000;

enum Open<'a> {
    List(Vec<Node<'a>>),
    Object(Vec<(Cow<'a, str>, Node<'a>)>, Option<Cow<'a, str>>),
}

/// Reads strict JSON. Comments, `{{variables}}` and concatenated values are errors here.
pub fn parse(text: &str) -> Result<Node<'_>, Problem> {
    let mut lexer = Lexer::new(text);
    let mut stack: Vec<(usize, Open<'_>)> = vec![];
    let mut root = None;
    let mut wants_value = true;
    let mut after_comma = false;
    while let Some(token) = lexer.next()? {
        let fail = |message: &str| Err(Problem::at(text, token.at, message));
        if root.is_some() {
            return fail("unexpected content here");
        }
        let node = match token.kind {
            Kind::LineComment | Kind::BlockComment => return fail("JSON has no comments"),
            Kind::Open if !wants_value => return fail("missing comma"),
            Kind::Open => {
                let is_key = matches!(stack.last(), Some((_, Open::Object(_, None))));
                if is_key {
                    return fail("missing field name");
                }
                if stack.len() == DEEPEST {
                    return fail("nested too deeply");
                }
                let open = match token.text {
                    "{" => Open::Object(vec![], None),
                    _ => Open::List(vec![]),
                };
                stack.push((token.at, open));
                after_comma = false;
                continue;
            }
            Kind::Comma => {
                if wants_value || stack.is_empty() {
                    return fail("missing value");
                }
                wants_value = true;
                after_comma = true;
                continue;
            }
            Kind::Colon => return fail("unexpected colon"),
            Kind::Close => {
                let Some((start, open)) = stack.pop() else {
                    return fail("unexpected closing bracket");
                };
                if after_comma {
                    return fail("unexpected comma before this");
                }
                let value = match (open, token.text) {
                    (Open::List(items), "]") => Value::List(items),
                    (Open::Object(fields, None), "}") => Value::Object(fields),
                    _ => return fail("this closing bracket does not match"),
                };
                Node {
                    raw: &text[start..token.at + 1],
                    value,
                }
            }
            Kind::Scalar if !wants_value => return fail("missing comma"),
            Kind::Scalar => {
                if let Some((_, Open::Object(_, key @ None))) = stack.last_mut() {
                    let Some(name) = unquote(token.text) else {
                        return fail("a field name must be in double quotes");
                    };
                    match lexer.next()? {
                        Some(next) if next.kind == Kind::Colon => {}
                        _ => return fail("missing colon after this name"),
                    }
                    *key = Some(name);
                    after_comma = false;
                    continue;
                }
                let Some(value) = scalar(token.text) else {
                    return fail("this is not a JSON value");
                };
                Node {
                    raw: token.text,
                    value,
                }
            }
        };
        after_comma = false;
        wants_value = false;
        match stack.last_mut() {
            None => root = Some(node),
            Some((_, Open::List(items))) => items.push(node),
            Some((_, Open::Object(fields, key))) => {
                fields.push((key.take().unwrap_or_default(), node));
            }
        }
    }
    root.ok_or_else(|| Problem::at(text, text.len(), "this JSON is incomplete"))
}

fn scalar(text: &str) -> Option<Value<'_>> {
    Some(match text {
        "null" => Value::Null,
        "true" => Value::Bool(true),
        "false" => Value::Bool(false),
        _ if text.starts_with('"') => Value::Text(unquote(text)?),
        _ => serde_json::from_str::<serde_json::Number>(text)
            .map(|_| Value::Number)
            .ok()?,
    })
}

/// The real text of a JSON string written with its quotes.
pub(crate) fn unquote(text: &str) -> Option<Cow<'_, str>> {
    let inner = text.strip_prefix('"')?.strip_suffix('"')?;
    if !inner.contains('\\') && !inner.bytes().any(|byte| byte < 0x20) {
        return Some(Cow::Borrowed(inner));
    }
    // Servers often break the `\ud83d\ude00` pair or leave a tab inside a string; read as far as possible.
    let parsed = serde_json::from_str::<String>(text);
    Some(Cow::Owned(parsed.unwrap_or_else(|_| inner.to_owned())))
}
