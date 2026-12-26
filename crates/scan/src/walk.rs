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
            let pair = pair_name(fields);
            for (key, child) in fields {
                if IDENTIFIERS.contains(&key.as_str()) || is_encoded(fields, key) {
                    continue;
                }
                let context = match pair {
                    Some(name) if key == "value" => Context::Field(name),
                    Some(_) if key == "key" || key == "name" => Context::Text,
                    _ => context_of(key, context),
                };
                into(key, child, context, pointer);
            }
        }
        _ => {}
    }
}

/// Tên của một dòng `{"name": …, "value": …}` hay `{"key": …, "value": …}`. Dòng kiểm tra thì tên
/// của ô được kiểm nằm ở `path`.
fn pair_name(fields: &Map<String, Value>) -> Option<&str> {
    fields.get("value")?;
    if fields.contains_key("check") {
        return fields.get("path").and_then(Value::as_str);
    }
    // Postman đánh dấu biến bí mật bằng `type`, lúc đó tên nào cũng là bí mật.
    if fields.get("type").is_some_and(|kind| kind == "secret") {
        return Some("secret");
    }
    let name = ["key", "name"].iter().find_map(|key| fields.get(*key));
    name.and_then(Value::as_str)
}

/// Body của một ví dụ nhị phân, viết base64.
fn is_encoded(fields: &Map<String, Value>, key: &str) -> bool {
    key == "body" && fields.get("base64").is_some_and(|value| value == true)
}

fn context_of<'a>(key: &'a str, around: Context<'a>) -> Context<'a> {
    match key {
        "url" | "uri" => Context::Url,
        "scripts" | "script" | "exec" => Context::Code,
        // `{"url": {"raw": …}}` của Postman.
        "raw" if around == Context::Url => Context::Url,
        // `{"script": {"exec": […]}}`: mọi thứ bên trong vẫn là mã.
        _ if around == Context::Code => around,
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
            "variable": [{"key": "lạ", "type": "secret", "value": "v"}],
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
            "/variable/0/value Field(\"secret\")",
        ] {
            assert!(seen.iter().any(|line| line == wanted), "{wanted}: {seen:?}");
        }
        assert!(
            !seen
                .iter()
                .any(|line| line.contains("base64") || line.starts_with("/id"))
        );
    }
}
