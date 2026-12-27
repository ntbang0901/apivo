//! Chỗ nào trong một phần tử là mật khẩu hay token người dùng gõ thẳng vào.

use s1post_runner::{MASK, Redactor};
use s1post_store::CheckDoc;
use serde_json::{Map, Value};

pub fn is_secret_param(kind: &str, name: &str) -> bool {
    kind == "apikey" && name == "value" || Redactor::new().named(name, "x") == MASK
}

/// Tên của ô trong bảng `[{ name, value }]`, ví dụ tham số gửi kèm khi xin token OAuth.
pub fn row_name(row: &Map<String, Value>) -> Option<&str> {
    row.get("value")?;
    row.get("name").or_else(|| row.get("key"))?.as_str()
}

pub fn each_secret(kind: &str, name: &str, value: &Value, tell: &mut impl FnMut(&str)) {
    match value {
        Value::String(text) if is_secret_param(kind, name) && !is_template(text) => tell(text),
        Value::Array(rows) => rows
            .iter()
            .for_each(|row| each_secret(kind, name, row, tell)),
        Value::Object(row) => {
            let own = row_name(row);
            for (key, value) in row {
                let name = own.filter(|_| key == "value").unwrap_or(key);
                each_secret(kind, name, value, tell);
            }
        }
        _ => {}
    }
}

/// Giá trị mong đợi sau khi che, khi tên nào đó trên đường dẫn nghe như của một bí mật.
pub fn hidden_expectation(check: &CheckDoc, strict: &Redactor) -> Option<String> {
    // Kiểu và độ dài không nói ra giá trị.
    if matches!(check.op.as_str(), "type" | "length") {
        return None;
    }
    let value = check.expected();
    let names = check.path.split(|c: char| "$.[]'\"/@()=, ".contains(c));
    let mut shown = names.map(|name| strict.field(name, &value));
    shown.find(|shown| *shown != value)
}

pub fn is_template(value: &str) -> bool {
    let value = value.trim();
    value.starts_with("{{") && value.ends_with("}}") && !value[2..].contains("{{")
}
