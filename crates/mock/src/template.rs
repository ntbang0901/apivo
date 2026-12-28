//! Replaces `{{...}}` in the body and headers of an example with data from the call.

use std::cell::RefCell;

use percent_encoding::percent_decode_str;
use s1post_dynamic::{
    expression::{Context, Expression, Outcome, Question, ResponseRef},
    generate,
};
use s1post_model::substitute;
use serde_json::Value;

use crate::{
    answer::Incoming,
    examples::body::{fields, pairs},
    json_text::each_variable,
    plan::Variables,
};

/// Inserted between the two `{` of text taken from the call, so it is not read as a variable.
const GUARD: char = '\u{10F5E1}';
/// Prefixes the names of variables that sit between two quotes of JSON.
const QUOTED: char = '\u{10F5E2}';

pub(crate) struct Template<'a> {
    pub call: &'a Incoming,
    /// The values of the `:name` and `{{name}}` segments of the path.
    pub captured: &'a [(String, String)],
    pub variables: &'a Variables,
    pub notes: RefCell<Vec<String>>,
}

fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut letters = value.chars().peekable();
    while let Some(letter) = letters.next() {
        out.push(letter);
        if letter == '{' && letters.peek() == Some(&'{') {
            out.push(GUARD);
        }
    }
    out
}

/// Text that can be placed between two JSON quotes.
fn quoted(value: &str) -> String {
    let text = Value::from(value).to_string();
    text[1..text.len() - 1].to_owned()
}

/// The single or double quoted strings after a function name. `None` when written otherwise.
fn arguments(mut rest: &str) -> Option<Vec<&str>> {
    let mut list = vec![];
    loop {
        let next = rest.trim_start();
        if next.is_empty() {
            return Some(list);
        }
        let quote = next.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
        let (value, after) = next[1..].split_once(quote)?;
        if next.len() == rest.len() {
            return None;
        }
        list.push(value);
        rest = after;
    }
}

/// `a.0.b`, with `\.` being a dot inside a name.
fn steps(path: &str) -> Vec<String> {
    let mut steps = vec![String::new()];
    let mut letters = path.chars().peekable();
    while let Some(letter) = letters.next() {
        match letter {
            '\\' if letters.peek() == Some(&'.') => {
                letters.next();
                push(&mut steps, '.');
            }
            '.' => steps.push(String::new()),
            other => push(&mut steps, other),
        }
    }
    steps
}

fn push(steps: &mut [String], letter: char) {
    if let Some(last) = steps.last_mut() {
        last.push(letter);
    }
}

fn text_of(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// One value is itself; several values are a JSON array.
fn joined(mut values: Vec<String>) -> Option<String> {
    match values.len() {
        0 => None,
        1 => values.pop(),
        _ => Some(Value::from(values).to_string()),
    }
}

impl Template<'_> {
    pub fn render(&self, text: &str) -> String {
        if !text.contains("{{") {
            return text.to_owned();
        }
        let lookup = |name: &str| self.value(name);
        substitute(text, &lookup, &mut vec![]).replace([GUARD, QUOTED], "")
    }

    /// Like [`Template::render`], but text from the call standing between two quotes is written by JSON rules,
    /// or a quote or newline in it would break the whole answer.
    pub fn render_json(&self, text: &str) -> String {
        if !text.contains("{{") {
            return text.to_owned();
        }
        self.render(&each_variable(text, |variable, is_quoted| {
            if is_quoted {
                format!("{{{{{QUOTED}{}", &variable[2..])
            } else {
                variable.to_owned()
            }
        }))
    }

    fn note(&self, note: String) {
        let mut notes = self.notes.borrow_mut();
        if !notes.contains(&note) {
            notes.push(note);
        }
    }

    fn value(&self, name: &str) -> Option<String> {
        let (name, is_quoted) = match name.strip_prefix(QUOTED) {
            Some(name) => (name.trim(), true),
            None => (name.trim(), false),
        };
        let given = |value: &str| match is_quoted {
            true => escape(&quoted(value)),
            false => escape(value),
        };
        for function in ["$body", "$queryParams", "$pathSegments", "$headers"] {
            let Some(rest) = name.strip_prefix(function) else {
                continue;
            };
            if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
                continue;
            }
            let value = arguments(rest).and_then(|args| self.request_value(function, &args));
            if value.is_none() {
                self.note(format!(
                    "kept {{{{{name}}}}} because the call has no such value"
                ));
            }
            return value.map(|value| given(&value));
        }
        let unsupported = ["vault:", "env:", "?", "$response"];
        if unsupported.iter().any(|start| name.starts_with(start)) {
            self.note(format!(
                "the mock could not compute {{{{{name}}}}}, so it was kept as is"
            ));
            return None;
        }
        if let Some((_, value)) = self.captured.iter().find(|(one, _)| one == name) {
            return Some(given(value));
        }
        if let Some(value) = self.variables.get(name) {
            return Some(value.to_owned());
        }
        if self.variables.is_secret(name) {
            self.note(format!(
                "{name} is a secret variable, so {{{{{name}}}}} was kept"
            ));
            return None;
        }
        if name.starts_with('$')
            && let Some(value) = generate(name)
        {
            return Some(given(&value));
        }
        match Expression::parse(name)? {
            Ok(expression) => match expression.evaluate(self) {
                Outcome::Value(value) => Some(escape(&value)),
                Outcome::Missing => None,
                Outcome::Failed(reason) => {
                    self.note(reason);
                    None
                }
            },
            Err(reason) => {
                self.note(reason);
                None
            }
        }
    }

    fn request_value(&self, function: &str, args: &[&str]) -> Option<String> {
        let first = args.first().copied();
        let default = || args.get(1).map(|text| (*text).to_owned());
        let call = self.call;
        match function {
            "$body" => {
                let raw = String::from_utf8_lossy(&call.body);
                let Some(path) = first else {
                    return Some(raw.into_owned());
                };
                let found = match fields(call) {
                    Some(fields) => {
                        let values = fields.into_iter().filter(|(name, _)| name == path);
                        joined(values.map(|(_, value)| value).collect())
                    }
                    None => {
                        let mut value: &Value = &serde_json::from_str(raw.trim()).ok()?;
                        let mut missing = false;
                        for step in steps(path) {
                            let next = match value {
                                Value::Array(items) => {
                                    step.parse().ok().and_then(|at: usize| items.get(at))
                                }
                                other => other.get(&step),
                            };
                            match next {
                                Some(next) => value = next,
                                None => {
                                    missing = true;
                                    break;
                                }
                            }
                        }
                        return if missing {
                            default()
                        } else {
                            Some(text_of(value))
                        };
                    }
                };
                found.or_else(default)
            }
            "$queryParams" => {
                let sent = call.query.as_deref().map(pairs).unwrap_or_default();
                let wanted = first?;
                let values = sent.into_iter().filter(|(name, _)| name == wanted);
                joined(values.map(|(_, value)| value).collect()).or_else(default)
            }
            "$pathSegments" => {
                let at: usize = first?.parse().ok()?;
                let path = call.path.trim_matches('/');
                let segment = path.split('/').filter(|one| !one.is_empty()).nth(at);
                // Split before decoding, so `%2F` stays inside one segment. The same for `:name` values.
                segment
                    .map(|one| percent_decode_str(one).decode_utf8_lossy().into_owned())
                    .or_else(default)
            }
            _ => joined(call.headers_named(first?)).or_else(default),
        }
    }
}

impl Context for Template<'_> {
    fn variable(&self, name: &str) -> Option<String> {
        let captured = self.captured.iter().find(|(one, _)| one == name);
        captured.map(|(_, value)| value.clone()).or_else(|| {
            self.variables
                .get(name)
                .map(|text| self.variables.fill(text))
        })
    }

    fn answer(&self, _: &Question) -> Option<String> {
        None
    }

    fn file(&self, _: &str) -> Result<Vec<u8>, String> {
        Err("the mock does not read local files".into())
    }

    fn response(&self, _: &ResponseRef) -> Result<Option<String>, String> {
        Err("the mock cannot get the response of another request".into())
    }
}
