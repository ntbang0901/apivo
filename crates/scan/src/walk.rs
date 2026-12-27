//! Đi qua mọi chuỗi trong một tài liệu đã đọc thành JSON: phần tử của workspace, collection hay
//! environment của Postman, file cấu hình bất kỳ.

use serde_json::{Map, Value};

use crate::Context;

/// Một chuỗi trong tài liệu.
pub struct Piece<'a> {
    /// JSON pointer tới chuỗi đó.
    pub pointer: &'a str,
    pub text: &'a str,
    pub context: Context<'a>,
}

/// Tên khóa chỉ để nhận ra phần tử, không bao giờ chứa bí mật.
const IDENTIFIERS: [&str; 6] = ["id", "_postman_id", "uid", "_exporter_id", "kind", "method"];

pub fn walk(value: &Value, visit: &mut dyn FnMut(Piece<'_>)) {
    let mut pointer = String::new();
    step(value, &mut pointer, Context::Text, visit);
}

fn step<'v>(
    value: &'v Value,
    pointer: &mut String,
    context: Context<'v>,
    visit: &mut dyn FnMut(Piece<'_>),
) {
    let mut into = |key: &str, value: &'v Value, context, pointer: &mut String| {
        let length = pointer.len();
        pointer.push('/');
        pointer.push_str(&key.replace('~', "~0").replace('/', "~1"));
        step(value, pointer, context, visit);
        pointer.truncate(length);
    };
    match value {
        Value::String(text) if !text.is_empty() => visit(Piece {
            pointer,
            text,
            context,
        }),
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                into(&index.to_string(), item, context, pointer);
            }
        }
        Value::Object(fields) => {
            let pair = pair_of(fields, context);
            for (key, child) in fields {
                if IDENTIFIERS.contains(&key.as_str())
                    || is_encoded(fields, key)
                    || is_column_kinds(key, child)
                    || is_cookie_jar(key, child)
                {
                    continue;
                }
                let context = match pair {
                    Some(named) if key == "value" => named,
                    Some(_) if key == "key" || key == "name" => Context::Text,
                    _ => context_of(key, context),
                };
                into(key, child, context, pointer);
            }
        }
        _ => {}
    }
}

/// Cách đọc `value` của một dòng `{"name": …, "value": …}` hay `{"key": …, "value": …}`. Dòng kiểm
/// tra thì tên của ô được kiểm nằm ở `path`.
fn pair_of<'v>(fields: &'v Map<String, Value>, around: Context<'v>) -> Option<Context<'v>> {
    fields.get("value")?;
    let text = |key: &str| fields.get(key).and_then(Value::as_str);
    if fields.contains_key("check") {
        return text("path").map(Context::Field);
    }
    let name = text("key").or_else(|| text("name"));
    let is_secret = match text("type") {
        // Biến bí mật của Postman, và ô xác thực bằng API key trong file của app.
        Some("secret" | "apikey") => true,
        // `{"apikey": [{"key": "value", "value": …}]}` của Postman.
        _ => name == Some("value") && around.name() == "apikey",
    };
    if is_secret {
        return Some(Context::Secret(name.unwrap_or_default()));
    }
    name.map(Context::Field)
}

/// Body của một ví dụ nhị phân, viết base64.
fn is_encoded(fields: &Map<String, Value>, key: &str) -> bool {
    key == "body" && fields.get("base64").is_some_and(|value| value == true)
}

/// Kiểu của từng cột trong một nguồn dataset, như `password: text`: tên cột nhạy cảm nhưng giá trị chỉ
/// là tên kiểu.
fn is_column_kinds(key: &str, value: &Value) -> bool {
    key == "columns"
        && value.as_object().is_some_and(|columns| {
            let mut kinds = columns.values().map(Value::as_str);
            kinds.all(|kind| matches!(kind, Some("text" | "number" | "boolean")))
        })
}

/// Kho cookie mà một cấu hình chạy chọn dùng: chữ này là lựa chọn, không phải cookie.
fn is_cookie_jar(key: &str, value: &Value) -> bool {
    key == "cookies" && matches!(value.as_str(), Some("own" | "shared"))
}

fn context_of<'a>(key: &'a str, around: Context<'a>) -> Context<'a> {
    match key {
        "url" | "uri" => Context::Url,
        "scripts" | "script" | "exec" => Context::Code,
        // Mock viết bằng JavaScript: mỗi kịch bản và mỗi file dùng chung là một đoạn mã.
        "code" if matches!(around, Context::Field("scenarios" | "helpers")) => Context::Code,
        // `{"url": {"raw": …}}` của Postman.
        "raw" if around == Context::Url => Context::Url,
        // `{"script": {"exec": […]}}`: mọi thứ bên trong vẫn là mã.
        _ if around == Context::Code => around,
        // Câu SQL của một view: `a.token = b.token` so hai cột chứ không viết ra giá trị nào.
        "query" if around == Context::Field("views") => Context::Code,
        // Chữ người dùng viết tự do, không phải giá trị của một ô mang tên khóa đó.
        "name" | "description" | "checks" | "tags" | "body" | "text" | "query" | "raw" | "path"
        | "value" | "variables" => Context::Text,
        _ => Context::Field(key),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn every_string_is_visited_with_the_name_that_holds_it() {
        let value = json!({
            "id": "bỏ qua",
            "url": "u",
            "headers": [{"name": "Authorization", "value": "a"}],
            "auth": {"kind": "bearer", "token": "t"},
            "scripts": {"afterResponse": "s"},
            "body": {"text": "b"},
            "examples": [{"response": {"base64": true, "body": "bỏ qua"}}],
            "folder": {"auth": {"type": "apikey", "key": "appid", "value": "v", "in": "header"}},
            "postman": {"type": "apikey", "apikey": [
                {"key": "key", "value": "appid"},
                {"key": "value", "value": "v"},
            ]},
            "variable": [{"key": "lạ", "type": "secret", "value": "v"}],
            "sources": [{"columns": {"password": "text", "tuổi": "number"}}],
            "views": [{"query": "SELECT 1"}],
            "table": {"columns": {"password": "text", "token": "t"}},
            "scenarios": [{"name": "default", "code": "c"}],
            "helpers": [{"name": "rest", "code": "c"}],
            "runs": [{"cookies": "own"}, {"cookies": "shared"}],
            "response": {"cookies": "sid=a"},
        });
        let mut seen = vec![];
        walk(&value, &mut |piece| {
            seen.push(format!("{} {:?}", piece.pointer, piece.context));
        });
        for wanted in [
            "/url Url",
            "/headers/0/value Field(\"Authorization\")",
            "/auth/token Field(\"token\")",
            "/scripts/afterResponse Code",
            "/body/text Text",
            "/variable/0/value Secret(\"lạ\")",
            "/folder/auth/value Secret(\"appid\")",
            "/postman/apikey/0/value Field(\"key\")",
            "/postman/apikey/1/value Secret(\"value\")",
            "/views/0/query Code",
            "/table/columns/token Field(\"token\")",
            "/scenarios/0/code Code",
            "/helpers/0/code Code",
            "/response/cookies Field(\"cookies\")",
        ] {
            assert!(seen.iter().any(|line| line == wanted), "{wanted}: {seen:?}");
        }
        assert!(!seen.iter().any(|line| line.contains("base64")
            || line.starts_with("/id")
            || line.starts_with("/sources")
            || line.starts_with("/runs")));
    }
}
