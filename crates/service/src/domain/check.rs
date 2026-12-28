//! The Tests table: names and errors of each row, suggestions from the response, and turning rows
//! into a script.

use s1post_store::{CheckDoc, CheckNote, ExampleDoc, check_script, describe_check};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::{ApiError, ctx::Ctx, route::Route};

/// Deep and long enough to choose from while the list stays usable.
const DEEPEST: usize = 6;
const MOST_PATHS: usize = 300;
/// Generated rows are only for the user to prune, so a large body is not listed in full.
const MOST_FIELDS: usize = 20;

pub(crate) fn routes() -> Vec<Route> {
    vec![
        Route::new("check.describe", describe),
        Route::new("check.script", script),
        Route::new("check.paths", paths),
        Route::new("check.fromResponse", from_response),
    ]
}

#[derive(Deserialize, TS)]
struct Rows {
    rows: Vec<CheckDoc>,
    /// The request's examples, for the "matches a saved example" row.
    examples: Vec<ExampleDoc>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
struct CheckLine {
    /// Name of the test this row produces.
    title: String,
    /// Why this row cannot run yet.
    problem: Option<String>,
    /// Equals `TestView.row` of the result this row produces.
    key: String,
}

async fn describe(_: Ctx, params: Rows) -> Result<Vec<CheckLine>, ApiError> {
    let line = |row: &CheckDoc| {
        let CheckNote {
            title,
            problem,
            key,
        } = describe_check(row, &params.examples);
        CheckLine {
            title,
            problem,
            key,
        }
    };
    Ok(params.rows.iter().map(line).collect())
}

/// A script doing the same as the rows, for editing by hand.
async fn script(_: Ctx, params: Rows) -> Result<String, ApiError> {
    Ok(check_script(&params.rows, &params.examples))
}

#[derive(Deserialize, TS)]
struct ResponseId {
    /// `SendReport.id`.
    id: String,
}

#[derive(Serialize, TS)]
struct JsonPlace {
    path: String,
    /// `string`, `number`, `integer`, `boolean`, `object`, `array` or `null`.
    kind: String,
}

/// Paths that exist in the JSON body. Empty for other bodies.
async fn paths(ctx: Ctx, params: ResponseId) -> Result<Vec<JsonPlace>, ApiError> {
    let body = ctx.response(&params.id)?.body.clone();
    let Some(body) = json_of(&body) else {
        return Ok(vec![]);
    };
    let mut found = vec![];
    walk(&body, "$".into(), 0, &mut found);
    Ok(found)
}

fn walk(value: &Value, path: String, depth: usize, found: &mut Vec<JsonPlace>) {
    if found.len() >= MOST_PATHS {
        return;
    }
    found.push(JsonPlace {
        path: path.clone(),
        kind: kind_of(value).into(),
    });
    if depth == DEEPEST {
        return;
    }
    match value {
        Value::Object(fields) => {
            for (name, value) in fields {
                walk(value, format!("{path}{}", step(name)), depth + 1, found);
            }
        }
        // Elements usually share a shape, so the first is enough.
        Value::Array(items) => {
            if let Some(first) = items.first() {
                walk(first, format!("{path}[0]"), depth + 1, found);
            }
        }
        _ => {}
    }
}

#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
struct FromResponse {
    id: String,
    status: u16,
    /// Milliseconds that send took.
    elapsed: f64,
    /// The response `Content-Type`, empty when absent.
    content_type: String,
}

/// A sensible set of rows to prune: status, time, content type and the types of the main fields.
async fn from_response(ctx: Ctx, params: FromResponse) -> Result<Vec<CheckDoc>, ApiError> {
    let body = ctx.response(&params.id)?.body.clone();
    let mut rows = vec![CheckDoc::new(
        "status",
        "",
        "equals",
        &params.status.to_string(),
    )];
    // Twice the margin, rounded up to half a second, so a slightly slow network does not fail the
    // test.
    let limit = ((params.elapsed * 2.0 / 500.0).ceil().max(1.0) * 500.0) as u64;
    rows.push(CheckDoc::new("time", "", "less", &limit.to_string()));
    let media = params
        .content_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim();
    if !media.is_empty() {
        rows.push(CheckDoc::new("header", "Content-Type", "contains", media));
    }
    if let Some(body) = json_of(&body) {
        rows.extend(shape_of(&body));
    }
    Ok(rows)
}

fn shape_of(body: &Value) -> Vec<CheckDoc> {
    let typed = |path: String, value: &Value| match value {
        Value::Null => CheckDoc::new("json", &path, "exists", ""),
        value => CheckDoc::new("json", &path, "type", kind_of(value)),
    };
    let fields = |root: &str, value: &Value| -> Vec<CheckDoc> {
        let fields = value.as_object().into_iter().flatten();
        fields
            .take(MOST_FIELDS)
            .map(|(name, value)| typed(format!("{root}{}", step(name)), value))
            .collect()
    };
    match body {
        Value::Object(_) => fields("$", body),
        Value::Array(items) => {
            let mut rows = vec![typed("$".into(), body)];
            rows.extend(
                items
                    .first()
                    .map(|first| fields("$[0]", first))
                    .unwrap_or_default(),
            );
            rows
        }
        value => vec![typed("$".into(), value)],
    }
}

fn json_of(body: &[u8]) -> Option<Value> {
    let body = body.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(body);
    serde_json::from_slice(body).ok()
}

fn kind_of(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(number) if number.is_f64() => "number",
        Value::Number(_) => "integer",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

/// One JSONPath step, written like the UI's `jsonPath`.
fn step(name: &str) -> String {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let is_plain = name
        .chars()
        .next()
        .is_some_and(|c| c.is_alphabetic() || c == '_')
        && name.chars().all(is_word);
    if is_plain {
        return format!(".{name}");
    }
    let quoted = name
        .replace('\\', r"\\")
        .replace('\'', r"\'")
        .replace('\n', r"\n")
        .replace('\r', r"\r")
        .replace('\t', r"\t");
    format!("['{quoted}']")
}
