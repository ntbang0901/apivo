use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::compact;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct EnvironmentDoc {
    #[serde(deserialize_with = "super::text")]
    pub name: String,
    #[serde(skip_serializing_if = "compact::blank")]
    pub description: String,
    /// Màu để nhận ra môi trường đang dùng, ví dụ đỏ cho production.
    #[serde(skip_serializing_if = "compact::blank")]
    pub color: String,
    /// Môi trường thật, dễ làm hỏng dữ liệu: app nhắc bằng màu ở quanh nút Gửi.
    #[serde(skip_serializing_if = "compact::off")]
    pub careful: bool,
    /// Hỏi lại trước khi gửi request có thể đổi dữ liệu.
    #[serde(skip_serializing_if = "compact::off")]
    pub confirm_changes: bool,
    /// ID environment mà environment này lấy biến từ đó trước khi thêm biến của mình.
    #[serde(skip_serializing_if = "compact::none")]
    pub extends: Option<String>,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub variables: Vec<VariableDoc>,
    #[serde(flatten)]
    #[ts(skip)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct VariableDoc {
    #[serde(deserialize_with = "super::text")]
    pub name: String,
    /// Giá trị chung, nằm trong file. Giá trị riêng của máy này để ở nơi khác.
    #[serde(skip_serializing_if = "compact::none")]
    pub value: Option<Value>,
    #[serde(skip_serializing_if = "compact::blank")]
    pub description: String,
    /// Giá trị của biến bí mật không bao giờ được ghi vào file.
    #[serde(skip_serializing_if = "compact::off")]
    pub secret: bool,
    #[serde(skip_serializing_if = "compact::on")]
    pub enabled: bool,
}

impl Default for VariableDoc {
    fn default() -> Self {
        Self {
            name: String::new(),
            value: None,
            description: String::new(),
            secret: false,
            enabled: true,
        }
    }
}

impl VariableDoc {
    pub fn new(name: impl Into<String>, value: impl Into<Value>) -> Self {
        Self {
            name: name.into(),
            value: Some(value.into()),
            ..Self::default()
        }
    }

    /// Tên mục trong két khi giá trị đúng là `{{vault:tên}}`. Đó là lời chỉ đường chứ không phải bí mật,
    /// nên được nằm trong file.
    pub fn vault_item(&self) -> Option<&str> {
        vault_reference(self.value.as_ref()?)
    }
}

pub(crate) fn vault_reference(value: &Value) -> Option<&str> {
    let text = value.as_str()?.trim();
    let name = text.strip_prefix("{{vault:")?.strip_suffix("}}")?;
    (!name.is_empty() && !name.contains(['{', '}'])).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_whole_reference_points_into_the_vault() {
        for (value, name) in [
            ("{{vault:Khóa Stripe}}", Some("Khóa Stripe")),
            (" {{vault:a}} ", Some("a")),
            ("Bearer {{vault:a}}", None),
            ("{{vault:}}", None),
            ("{{vault:a}}s3cr3t{{vault:b}}", None),
            ("{{token}}", None),
            ("", None),
        ] {
            assert_eq!(VariableDoc::new("x", value).vault_item(), name, "{value}");
        }
    }
}
