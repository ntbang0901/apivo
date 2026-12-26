//! Tab Tests của Thunder Client là một bảng, không có code: mỗi dòng thành một `pm.test` hoặc một lệnh
//! đặt biến.

use s1post_store::Scripts;
use serde_json::Value;

use crate::{
    Bundle,
    foreign::{field_of, quote},
    script::check,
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
        match line(&kind, &custom, &action, &value) {
            Some(line) => lines.push(line),
            None => bundle.note(
                at,
                format!("chưa chuyển được dòng test `{kind} {custom} {action} {value}`"),
            ),
        }
    }
    if lines.is_empty() {
        return;
    }
    // Bảng test chạy trước script sau khi nhận, như trong Thunder Client.
    if !scripts.after_response.is_empty() {
        lines.push(String::new());
        lines.push(scripts.after_response.clone());
    }
    scripts.after_response = lines.join("\n");
}

/// Giá trị của response mà một dòng nói tới.
fn actual(kind: &str, custom: &str) -> Option<String> {
    Some(match kind {
        "res-code" => "pm.response.code".to_owned(),
        "res-time" => "pm.response.responseTime".to_owned(),
        "res-body" => "pm.response.text()".to_owned(),
        "res-size" | "content-length" => "pm.response.size().body".to_owned(),
        "content-type" => "pm.response.headers.get('Content-Type')".to_owned(),
        "res-header" => format!("pm.response.headers.get({})", quote(custom)),
        "json-query" | "set-env-var" => {
            let path = custom.strip_prefix("json").unwrap_or(custom);
            let path = match path.chars().next() {
                None => String::new(),
                Some('.' | '[') => path.to_owned(),
                Some(_) => format!(".{path}"),
            };
            // Đường dẫn chỉ gồm tên, chỉ số và dấu chấm thì mới đặt thẳng vào code được.
            let is_plain = path
                .chars()
                .all(|c| c.is_alphanumeric() || "._[]\"'-$".contains(c))
                && !path.contains("..");
            if !is_plain {
                return None;
            }
            format!("pm.response.json(){}", path.replace('.', "?."))
        }
        _ => return None,
    })
}

fn line(kind: &str, custom: &str, action: &str, value: &str) -> Option<String> {
    if kind == "set-env-var" {
        let name = value.trim().trim_start_matches("{{").trim_end_matches("}}");
        let source = if custom.starts_with("header.") {
            format!(
                "pm.response.headers.get({})",
                quote(custom.trim_start_matches("header."))
            )
        } else {
            actual("set-env-var", custom)?
        };
        return Some(format!("pm.environment.set({}, {source});", quote(name)));
    }
    let actual = actual(kind, custom)?;
    let operator = match action.to_ascii_lowercase().as_str() {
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
        "isobject" => "isJson",
        "isnull" => "isNull",
        "isempty" => "isEmpty",
        "isnotempty" => "isNotEmpty",
        "exists" => "isDefined",
        _ => return None,
    };
    // Thunder Client so bằng theo chữ: `200` với `"200"` là giống nhau.
    let check = match operator {
        "eq" | "neq" if !value.contains("{{") => {
            let not = if operator == "neq" { ".not" } else { "" };
            format!(
                "pm.expect(String({actual})).to{not}.equal({})",
                quote(value)
            )
        }
        operator => check(&actual, operator, value)?,
    };
    let what = if custom.is_empty() { kind } else { custom };
    let name = format!("{what} {action} {value}");
    Some(format!(
        "pm.test({}, () => {check});",
        quote(name.trim_end())
    ))
}
