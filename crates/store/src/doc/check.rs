use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::compact;

/// Một dòng của bảng kiểm tra: xem gì, so thế nào, mong đợi gì.
///
/// `check` và `is` là chữ chứ không phải enum, nên dòng do bản app mới hơn ghi vẫn đọc được và được
/// giữ nguyên.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct CheckDoc {
    /// `status`, `time`, `size`, `header`, `cookie`, `body`, `json`, `xpath`, `css`, `schema`
    /// hoặc `example`.
    #[serde(deserialize_with = "super::text")]
    pub check: String,
    /// Tên header hay cookie, JSONPath, XPath, bộ chọn CSS, hoặc tên ví dụ.
    #[serde(
        deserialize_with = "super::text",
        skip_serializing_if = "compact::blank"
    )]
    pub path: String,
    #[serde(
        rename = "is",
        deserialize_with = "super::text",
        skip_serializing_if = "compact::blank"
    )]
    pub op: String,
    /// Giá trị mong đợi, nhận `{{biến}}`. Khoảng viết `200..299`.
    #[serde(skip_serializing_if = "compact::none")]
    pub value: Option<Value>,
    /// Tên test do người dùng đặt. Trống thì app tự đặt.
    #[serde(
        deserialize_with = "super::text",
        skip_serializing_if = "compact::blank"
    )]
    pub name: String,
    #[serde(skip_serializing_if = "compact::on")]
    pub enabled: bool,
    #[serde(flatten)]
    #[ts(skip)]
    pub extra: Map<String, Value>,
}

impl Default for CheckDoc {
    fn default() -> Self {
        Self {
            check: String::new(),
            path: String::new(),
            op: String::new(),
            value: None,
            name: String::new(),
            enabled: true,
            extra: Map::new(),
        }
    }
}

/// Dòng kiểm tra không có tên riêng: hai dòng là một khi xem cùng một chỗ theo cùng một cách. Trả về
/// `None` khi `row` không phải dòng kiểm tra.
pub(crate) fn same_check(row: &Map<String, Value>) -> Option<String> {
    row.contains_key("check").then(|| {
        let part = |key| row.get(key).and_then(Value::as_str).unwrap_or_default();
        [part("check"), part("path"), part("is")].join("\n")
    })
}

impl CheckDoc {
    pub fn new(check: &str, path: &str, op: &str, value: &str) -> Self {
        Self {
            check: check.into(),
            path: path.into(),
            op: op.into(),
            value: (!value.is_empty()).then(|| value.into()),
            ..Self::default()
        }
    }

    /// Giá trị mong đợi dưới dạng chữ, kể cả khi file ghi số hay `true`.
    pub fn expected(&self) -> String {
        match &self.value {
            None | Some(Value::Null) => String::new(),
            Some(Value::String(text)) => text.clone(),
            Some(value) => value.to_string(),
        }
    }
}
