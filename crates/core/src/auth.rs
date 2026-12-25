use serde_json::{Map, Value};

use crate::value_to_text;

/// Cấu hình xác thực của một request: kiểu và các tham số của kiểu đó.
///
/// Tham số để dạng `Value` vì mỗi kiểu có bộ khóa riêng, và script được phép sửa chúng.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Auth {
    /// Tên kiểu như trong file Postman: `basic`, `bearer`, `awsv4`…
    pub kind: String,
    pub params: Map<String, Value>,
}

impl Auth {
    pub fn new(kind: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            params: Map::new(),
        }
    }

    pub fn with(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.params.insert(key.into(), value.into());
        self
    }

    /// Tham số ở dạng chữ. `null` và thiếu khóa đều là `None`.
    pub fn text(&self, key: &str) -> Option<String> {
        self.params
            .get(key)
            .filter(|value| !value.is_null())
            .map(value_to_text)
    }

    /// Tham số bật tắt. Chuỗi `"true"` cũng tính là bật vì file Postman hay ghi như vậy.
    pub fn flag(&self, key: &str) -> bool {
        match self.params.get(key) {
            Some(Value::Bool(on)) => *on,
            Some(Value::String(text)) => text == "true",
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_reads_numbers_and_skips_null() {
        let auth = Auth::new("hawk")
            .with("timestamp", 1700000000)
            .with("nonce", Value::Null);
        assert_eq!(auth.text("timestamp").as_deref(), Some("1700000000"));
        assert_eq!(auth.text("nonce"), None);
        assert_eq!(auth.text("missing"), None);
    }

    #[test]
    fn flag_accepts_bool_and_text() {
        let auth = Auth::new("oauth1")
            .with("a", true)
            .with("b", "true")
            .with("c", "false");
        assert!(auth.flag("a") && auth.flag("b"));
        assert!(!auth.flag("c") && !auth.flag("missing"));
    }
}
