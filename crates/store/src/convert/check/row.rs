//! Turns one table row into a `pm.test`: a readable name and a call into `runtime.js`.

use std::hash::{DefaultHasher, Hash, Hasher};

use serde_json::{Value, json};

use super::{Wording, before, one_line, path, why::Why};
use crate::{CheckDoc, ExampleDoc, compact};

/// The test name a row will produce, and why it cannot run yet.
#[derive(Clone, Debug, PartialEq)]
pub struct CheckNote {
    pub title: String,
    pub problem: Option<String>,
    /// Finds this row in the results without the test name: names go through the secret redactor, and
    /// two rows can share one. Changing any field of the row changes the key.
    pub key: String,
}

/// Why a row cannot run.
pub(super) enum Problem {
    /// Still being written, there is nothing to check yet.
    Unfinished(Why),
    /// It can never pass, so the test has to fail rather than be skipped silently.
    Broken(Why),
    /// Written by a newer app.
    Unknown,
}

/// A longer expected value is cut in names and messages.
const SHOWN: usize = 60;

pub fn describe(row: &CheckDoc, examples: &[ExampleDoc]) -> CheckNote {
    CheckNote {
        title: title(row),
        problem: call(row, examples).err().map(|problem| {
            let why = match problem {
                Problem::Unfinished(why) | Problem::Broken(why) => why,
                Problem::Unknown => Why::UnknownKind,
            };
            why.say(Wording::Current)
        }),
        key: key(row),
    }
}

fn key(row: &CheckDoc) -> String {
    let mut hasher = DefaultHasher::new();
    let text = compact::to_value(row).map(|row| row.to_string());
    text.unwrap_or_default().hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// The name this row's test reports when it runs, and the row's key.
pub(super) fn reported(
    row: &CheckDoc,
    examples: &[ExampleDoc],
    wording: Wording,
) -> (String, String) {
    let title = titled(row, wording);
    let name = match call(row, examples) {
        Err(Problem::Unfinished(why)) => skipped_name(&title, &why.say(wording)),
        Err(Problem::Unknown) => skipped_name(&title, &Why::UnknownKind.say(wording)),
        _ => title,
    };
    (name, key(row))
}

fn titled(row: &CheckDoc, wording: Wording) -> String {
    match wording {
        Wording::Current => title(row),
        // A name the user typed is the same in both.
        Wording::Before if !row.name.trim().is_empty() => row.name.trim().to_owned(),
        Wording::Before => before::title(row),
    }
}

/// A row that cannot run yet is skipped, and the name says why.
fn skipped_name(title: &str, why: &str) -> String {
    format!("{title} ({why})")
}

pub(super) fn test(row: &CheckDoc, examples: &[ExampleDoc], wording: Wording) -> String {
    let title = titled(row, wording);
    let skipped = |why: Why| {
        let name = skipped_name(&title, &why.say(wording));
        format!("pm.test.skip({});", quoted(&name))
    };
    match call(row, examples) {
        Ok(call) => format!("pm.test({}, () => {call});", quoted(&title)),
        Err(Problem::Unfinished(why)) => skipped(why),
        Err(Problem::Unknown) => skipped(Why::UnknownKind),
        Err(Problem::Broken(why)) => {
            let why = quoted(&why.say(wording));
            format!("pm.test({}, () => fail({why}));", quoted(&title))
        }
    }
}

/// Which comparisons work on which part.
fn allowed(check: &str) -> Option<&'static [&'static str]> {
    const NUMBER: &[&str] = &["equals", "notEquals", "greater", "less", "between"];
    const TEXT: &[&str] = &[
        "equals",
        "notEquals",
        "contains",
        "notContains",
        "matches",
        "startsWith",
        "endsWith",
        "exists",
        "notExists",
        "empty",
        "notEmpty",
        "length",
        "greater",
        "less",
        "between",
    ];
    const FOUND: &[&str] = &[
        "equals",
        "notEquals",
        "contains",
        "notContains",
        "matches",
        "startsWith",
        "endsWith",
        "exists",
        "notExists",
        "empty",
        "notEmpty",
        "length",
        "greater",
        "less",
        "between",
        "every",
        "some",
    ];
    const VALUE: &[&str] = &[
        "equals",
        "notEquals",
        "contains",
        "notContains",
        "matches",
        "startsWith",
        "endsWith",
        "exists",
        "notExists",
        "empty",
        "notEmpty",
        "length",
        "greater",
        "less",
        "between",
        "every",
        "some",
        "type",
    ];
    const WHOLE: &[&str] = &["matches"];
    Some(match check {
        "status" | "time" | "size" => NUMBER,
        "header" | "cookie" | "body" => TEXT,
        "xpath" | "css" => FOUND,
        "json" => VALUE,
        "schema" | "example" => WHOLE,
        _ => return None,
    })
}

fn call(row: &CheckDoc, examples: &[ExampleDoc]) -> Result<String, Problem> {
    let ops = allowed(&row.check).ok_or(Problem::Unknown)?;
    let op = match (row.op.as_str(), ops) {
        // With only one comparison, a hand-written file does not need to name it.
        ("", [only]) => only,
        (op, _) => op,
    };
    if !ops.contains(&op) {
        return Err(if op.is_empty() {
            Problem::Unfinished(Why::NoComparison)
        } else {
            Problem::Unknown
        });
    }
    if row.check == "example" {
        return example(row, examples);
    }
    let found = found(row)?;
    let value = row.expected();
    let needs_value = !matches!(
        op,
        "equals" | "notEquals" | "exists" | "notExists" | "empty" | "notEmpty"
    ) || matches!(row.check.as_str(), "status" | "time" | "size");
    if needs_value && value.trim().is_empty() {
        return Err(Problem::Unfinished(Why::NoExpected));
    }
    if row.check == "schema" {
        if !value.contains("{{") && !matches!(serde_json::from_str(&value), Ok(Value::Object(_))) {
            return Err(Problem::Broken(Why::SchemaNotObject));
        }
        return Ok(format!("schema({found}, {})", typed(&value)));
    }
    let name = match op {
        "type" => "isType",
        "empty" => "isEmpty",
        "length" => "hasLength",
        op => op,
    };
    let counts = matches!(row.check.as_str(), "status" | "time" | "size")
        || matches!(op, "greater" | "less" | "between" | "length");
    let expected = |text: &str| match counts {
        true => counted(text),
        false => Ok(typed(text)),
    };
    Ok(match op {
        "exists" | "notExists" | "empty" | "notEmpty" => format!("{name}({found})"),
        "between" => {
            let (from, to) = value
                .split_once("..")
                .filter(|(from, to)| !from.trim().is_empty() && !to.trim().is_empty())
                .ok_or(Problem::Unfinished(Why::HalfRange))?;
            let ends = (expected(from)?, expected(to)?);
            if let (Some(low), Some(high)) = (number(from), number(to))
                && low > high
            {
                let (from, to) = (from.to_owned(), to.to_owned());
                return Err(Problem::Broken(Why::BackwardsRange { from, to }));
            }
            format!("{name}({found}, {}, {})", ends.0, ends.1)
        }
        _ => format!("{name}({found}, {})", expected(&value)?),
    })
}

/// The expected value of a numeric comparison. With text like `2xx` or `500ms` the comparison would
/// never be true, and "is not" would always be.
fn counted(text: &str) -> Result<String, Problem> {
    if text.contains("{{") {
        return Ok(format!("numeric({})", typed(text)));
    }
    match number(text) {
        Some(_) => Ok(quoted(text)),
        None => Err(Problem::Broken(Why::NotANumber(short(text)))),
    }
}

/// The same ways of writing numbers that `decimal` in `runtime.js` accepts.
fn number(text: &str) -> Option<f64> {
    let text = text.trim();
    let is_digits = text.chars().all(|c| "0123456789+-.eE".contains(c));
    is_digits.then(|| text.parse().ok()).flatten()
}

/// The call that takes out what is checked.
fn found(row: &CheckDoc) -> Result<String, Problem> {
    let path = row.path.trim();
    let named = |missing: Why| {
        if path.is_empty() {
            Err(Problem::Unfinished(missing))
        } else {
            Ok(typed(path))
        }
    };
    Ok(match row.check.as_str() {
        "status" => "statusCode()".into(),
        "time" => "responseTime()".into(),
        "size" => "bodySize()".into(),
        "body" => "bodyText()".into(),
        "header" => format!("header({})", named(Why::NoHeaderName)?),
        "cookie" => format!("cookie({})", named(Why::NoCookieName)?),
        "css" => {
            let (selector, attribute) = attribute_of(path);
            if selector.is_empty() {
                return Err(Problem::Unfinished(Why::NoSelector));
            }
            format!("css({}, {})", typed(selector), json!(attribute))
        }
        "xpath" => {
            if path.is_empty() {
                return Err(Problem::Unfinished(Why::NoXpath));
            }
            let found = path::xpath(path).map_err(Problem::Broken)?;
            format!(
                "xpath({}, {}, {})",
                quoted(path),
                one_line(&Value::Array(found.steps).to_string()),
                one_line(&json!(found.attribute).to_string())
            )
        }
        // `json` and `schema`: an empty path means the whole body.
        _ => {
            let steps = path::json(path).map_err(Problem::Broken)?;
            let name = if path.is_empty() { "body" } else { path };
            let steps = one_line(&Value::Array(steps).to_string());
            format!("json({}, {steps})", quoted(name))
        }
    })
}

/// `a.next@href` is the `href` attribute of `a.next`. A CSS selector never ends in `@name`.
fn attribute_of(selector: &str) -> (&str, Option<&str>) {
    let is_name = |name: &str| {
        !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ':'))
    };
    match selector.rsplit_once('@') {
        Some((selector, name)) if is_name(name) => (selector.trim(), Some(name)),
        _ => (selector, None),
    }
}

fn example(row: &CheckDoc, examples: &[ExampleDoc]) -> Result<String, Problem> {
    let name = row.path.as_str();
    if name.is_empty() {
        return Err(Problem::Unfinished(Why::NoExample));
    }
    let example = examples
        .iter()
        .find(|example| example.name == name)
        .ok_or_else(|| Problem::Broken(Why::MissingExample(name.to_owned())))?;
    let response = &example.response;
    if response.base64 || response.cut {
        let why = if response.cut {
            Why::ExampleCut
        } else {
            Why::ExampleBinary
        };
        return Err(Problem::Broken(why));
    }
    let rules = &example.rules;
    // Only the status and body are compared, so there is nothing to ignore for `header:…`.
    let skips_status = rules.ignored.iter().any(|text| text.trim() == "status");
    let ignored: Vec<Value> = rules
        .ignored
        .iter()
        .filter(|text| text.trim().starts_with('$'))
        .filter_map(|text| path::json(text).ok())
        .map(Value::Array)
        .collect();
    let rules = json!({
        "ignored": ignored,
        "anyOrder": rules.any_order,
        "key": rules.key,
        "keyOrder": rules.key_order,
    });
    Ok(format!(
        "likeExample({}, {}, {})",
        if skips_status { 0 } else { response.status },
        quoted(&response.body),
        one_line(&rules.to_string())
    ))
}

fn title(row: &CheckDoc) -> String {
    if !row.name.trim().is_empty() {
        return row.name.trim().to_owned();
    }
    let path = short(row.path.trim());
    let expected = row.expected();
    let value = match expected.as_str() {
        "" => "\"\"".to_owned(),
        value => short(value),
    };
    let subject = match row.check.as_str() {
        "status" => "Status code".into(),
        "time" => "Time".into(),
        "size" => "Body size".into(),
        "body" => "Body".into(),
        "header" => format!("Header {path}"),
        "cookie" => format!("Cookie {path}"),
        "json" | "schema" if path.is_empty() || path == "$" => "Body".into(),
        "json" | "schema" | "xpath" | "css" => path.clone(),
        "example" => return format!("Same as saved example “{path}”"),
        other => return format!("Check “{}”", short(other)),
    };
    if row.check == "schema" {
        return format!("{subject} matches JSON Schema");
    }
    let unit = match row.check.as_str() {
        "time" => " ms",
        "size" if value == "1" => " byte",
        "size" => " bytes",
        _ => "",
    };
    let less = if row.check == "time" {
        "under"
    } else {
        "less than"
    };
    match row.op.as_str() {
        "equals" => format!("{subject} equals {value}{unit}"),
        "notEquals" => format!("{subject} is not {value}{unit}"),
        "greater" => format!("{subject} is greater than {value}{unit}"),
        "less" => format!("{subject} is {less} {value}{unit}"),
        "between" => format!(
            "{subject} is between {}{unit}",
            value.replace("..", " and ")
        ),
        "contains" => format!("{subject} contains {value}"),
        "notContains" => format!("{subject} doesn't contain {value}"),
        "matches" => format!("{subject} matches {value}"),
        "startsWith" => format!("{subject} starts with {value}"),
        "endsWith" => format!("{subject} ends with {value}"),
        "type" => format!("{subject} has type {}", kind_name(&expected)),
        "exists" => format!("{subject} exists"),
        "notExists" => format!("{subject} doesn't exist"),
        "empty" => format!("{subject} is empty"),
        "notEmpty" => format!("{subject} is not empty"),
        "length" => format!("{subject} has length {value}"),
        "every" => format!("Every item of {subject} equals {value}"),
        "some" => format!("{subject} has an item equal to {value}"),
        other => format!("{subject} {}", short(other)),
    }
}

fn kind_name(kind: &str) -> String {
    match kind {
        "string" | "number" | "integer" | "boolean" | "object" | "array" | "null" => {
            kind.to_owned()
        }
        other => short(other),
    }
}

pub(super) fn short(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(SHOWN) {
        Some((cut, _)) => format!("{}…", &line[..cut]),
        None => line,
    }
}

/// The user's text as a JavaScript string.
fn quoted(text: &str) -> String {
    one_line(&Value::from(text).to_string())
}

/// Like `quoted`, and replaces `{{variable}}` at run time.
fn typed(text: &str) -> String {
    if text.contains("{{") {
        format!("pm.variables.replaceIn({})", quoted(text))
    } else {
        quoted(text)
    }
}
