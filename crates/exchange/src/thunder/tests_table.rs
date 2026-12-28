//! Thunder Client's Tests tab is a table with no code: each row becomes a `pm.test` or a variable-setting
//! statement.

use s1post_core::APP_NAME;
use s1post_store::Scripts;
use serde_json::Value;

use crate::{
    Bundle,
    foreign::{field_of, quote},
    script::{Dialect, check, translate},
};

pub(super) fn add(rows: &[Value], at: &str, scripts: &mut Scripts, bundle: &mut Bundle) {
    let mut lines = vec![];
    for row in rows {
        let kind = field_of(row, "type");
        let custom = field_of(row, "custom");
        let action = field_of(row, "action");
        let value = field_of(row, "value");
        if kind.is_empty() {
            continue;
        }
        let found = match kind.as_str() {
            "set-env-var" | "set-var" => set_variable(&custom, &value, at, bundle),
            _ => line(&kind, &custom, &action, &value),
        };
        match found {
            Some(line) => lines.push(line),
            None => bundle.note(
                at,
                format!("could not convert the test row `{kind} {custom} {action} {value}`"),
            ),
        }
    }
    if lines.is_empty() {
        return;
    }
    // The test table runs before the post-response script, as in Thunder Client.
    if !scripts.after_response.is_empty() {
        lines.push(String::new());
        lines.push(scripts.after_response.clone());
    }
    scripts.after_response = lines.join("\n");
}

/// The part of the response a row refers to.
fn actual(kind: &str, custom: &str) -> Option<String> {
    Some(match kind {
        "res-code" => "pm.response.code".to_owned(),
        "res-time" => "pm.response.responseTime".to_owned(),
        "res-body" => "pm.response.text()".to_owned(),
        "res-size" | "content-length" => "pm.response.size().body".to_owned(),
        "content-type" => "pm.response.headers.get('Content-Type')".to_owned(),
        "res-header" => format!("pm.response.headers.get({})", quote(custom)),
        "json-query" => json_path(custom)?,
        // Picking a header from the list puts its name straight into the first column.
        header if header.starts_with(|c: char| c.is_ascii_uppercase()) => {
            format!("pm.response.headers.get({})", quote(header))
        }
        _ => return None,
    })
}

/// `json.data-id.0` into `pm.response.json()?.['data-id']?.[0]`. `None` when the path cannot be read,
/// since one mistake would break the whole script.
fn json_path(custom: &str) -> Option<String> {
    let path = custom.strip_prefix("json").unwrap_or(custom);
    let mut rest = path.strip_suffix('.').unwrap_or(path);
    let mut out = "pm.response.json()".to_owned();
    let mut is_first = true;
    while !rest.is_empty() {
        if let Some(inside) = rest.strip_prefix('[') {
            let (key, after) = inside.split_once(']')?;
            let is_quoted = ['\'', '"'].iter().any(|mark| {
                key.len() > 1
                    && key.starts_with(*mark)
                    && key.ends_with(*mark)
                    && key.matches(*mark).count() == 2
            });
            let is_index = !key.is_empty() && key.chars().all(|c| c.is_ascii_digit());
            if !is_index && (!is_quoted || key.contains(['\\', '\n'])) {
                return None;
            }
            out.push_str(&format!("?.[{key}]"));
            rest = after;
        } else {
            let text = match rest.strip_prefix('.') {
                Some(text) => text,
                None if is_first => rest,
                None => return None,
            };
            let end = text.find(['.', '[']).unwrap_or(text.len());
            let (name, after) = text.split_at(end);
            let is_word = |c: char| c.is_alphanumeric() || "_$-".contains(c);
            if name.is_empty() || !name.chars().all(is_word) {
                return None;
            }
            let is_index = name.chars().all(|c| c.is_ascii_digit());
            let is_plain = !name.contains('-') && !name.starts_with(|c: char| c.is_ascii_digit());
            out.push_str(&match (is_index, is_plain) {
                (true, _) => format!("?.[{name}]"),
                (_, true) => format!("?.{name}"),
                _ => format!("?.['{name}']"),
            });
            rest = after;
        }
        is_first = false;
    }
    Some(out)
}

/// A "Set Env Variable" row: the first column is the source, the last is `{{name}}` or `{{name, local}}`.
fn set_variable(custom: &str, value: &str, at: &str, bundle: &mut Bundle) -> Option<String> {
    let is_code = custom.contains(['\n', ';']) || custom.contains("tc.");
    if is_code {
        return Some(code(custom, at, bundle));
    }
    let target = value.trim().trim_start_matches("{{").trim_end_matches("}}");
    let (name, scope) = target.split_once(',').unwrap_or((target, ""));
    let scope = match scope.trim() {
        "local" => "pm.collectionVariables",
        "global" => "pm.globals",
        "" => "pm.environment",
        _ => return None,
    };
    if name.trim().is_empty() {
        return None;
    }
    let name = quote(name.trim());
    let source = match custom {
        "delete" => return Some(format!("{scope}.unset({name});")),
        "null" => "''".to_owned(),
        "text" => "pm.response.text()".to_owned(),
        custom => {
            if let Some(header) = custom.strip_prefix("header.") {
                format!("pm.response.headers.get({})", quote(header))
            } else if let Some(cookie) = custom.strip_prefix("cookie.") {
                format!("pm.cookies.get({})", quote(cookie))
            } else if custom == "json" || custom.starts_with("json.") || custom.starts_with("json[")
            {
                json_path(custom)?
            } else {
                quote(custom)
            }
        }
    };
    Some(format!("{scope}.set({name}, {source});"))
}

/// The source cell holds a whole piece of code.
fn code(source: &str, at: &str, bundle: &mut Bundle) -> String {
    let translated = translate(source, Dialect::Thunder);
    for (_, name) in &translated.left {
        bundle.note(
            at,
            format!(
                "the test row uses {name}, which {APP_NAME} does not have yet; fix it in the \
                 post-response script"
            ),
        );
    }
    let uses_json = source.contains("json.") || source.contains("json[");
    let declares = ["var json", "let json", "const json"]
        .iter()
        .any(|words| source.contains(words));
    match uses_json && !declares {
        true => format!(
            "{{\n  const json = pm.response.json();\n  {}\n}}",
            translated.code
        ),
        false => format!("{{\n{}\n}}", translated.code),
    }
}

fn line(kind: &str, custom: &str, action: &str, value: &str) -> Option<String> {
    let actual = actual(kind, custom)?;
    let action_name = action.to_ascii_lowercase();
    let what = if custom.is_empty() { kind } else { custom };
    let name = format!("{what} {action} {value}");
    let name = quote(name.trim_end());
    let check = match action_name.as_str() {
        "isjson" if kind == "res-body" => {
            let not = if value == "false" { "" } else { ".not" };
            format!("pm.expect(() => JSON.parse({actual})).to{not}.throw()")
        }
        "istype" => match value.trim().to_ascii_lowercase().as_str() {
            kind @ ("string" | "number" | "boolean" | "array" | "object") => {
                format!("pm.expect({actual}).to.be.a('{kind}')")
            }
            "null" => format!("pm.expect({actual}).to.be.null"),
            "undefined" => format!("pm.expect({actual}).to.be.undefined"),
            _ => return None,
        },
        action => compare(&actual, action, value)?,
    };
    Some(format!("pm.test({name}, () => {check});"))
}

fn compare(actual: &str, action: &str, value: &str) -> Option<String> {
    let operator = match action {
        "equal" => "eq",
        "notequal" => "neq",
        "<" => "lt",
        "<=" => "lte",
        ">" => "gt",
        ">=" => "gte",
        "contains" => "contains",
        "notcontains" => "notContains",
        "length" | "count" => "length",
        "matches" => "matches",
        "notmatches" => "notMatches",
        "startswith" => "startsWith",
        "endswith" => "endsWith",
        "isnumber" => "isNumber",
        "isstring" => "isString",
        "isboolean" => "isBoolean",
        "isarray" => "isArray",
        "isobject" | "isjson" => "isJson",
        "isnull" => "isNull",
        "isempty" => "isEmpty",
        "isnotempty" => "isNotEmpty",
        "exists" => "isDefined",
        _ => return None,
    };
    // Thunder Client compares as text: `200` and `"200"` are equal.
    match operator {
        "eq" | "neq" if !value.contains("{{") => {
            let not = if operator == "neq" { ".not" } else { "" };
            Some(format!(
                "pm.expect(String({actual})).to{not}.equal({})",
                quote(value)
            ))
        }
        operator => check(actual, operator, value),
    }
}
