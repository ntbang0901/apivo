use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use super::{BodyDoc, Field};
use crate::compact;

/// Một cặp request và response đã lưu làm ví dụ.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ExampleDoc {
    pub id: String,
    #[serde(deserialize_with = "super::text")]
    pub name: String,
    #[serde(skip_serializing_if = "compact::none")]
    pub request: Option<ExampleRequest>,
    pub response: ExampleResponse,
    /// Mỗi lần gửi lại thì so với ví dụ này. Một request chỉ có một mốc, có dư thì tính cái đứng trước.
    #[serde(skip_serializing_if = "compact::off")]
    pub baseline: bool,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub rules: CompareRules,
    #[serde(skip_serializing_if = "Map::is_empty")]
    #[ts(skip)]
    pub other: Map<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ExampleRequest {
    pub method: String,
    #[serde(deserialize_with = "super::text")]
    pub url: String,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub params: Vec<Field>,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub path_params: Vec<Field>,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub headers: Vec<Field>,
    #[serde(skip_serializing_if = "compact::is_default")]
    pub body: BodyDoc,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ExampleResponse {
    /// 0 khi người dùng chưa ghi mã trạng thái.
    #[serde(skip_serializing_if = "compact::is_default")]
    pub status: u16,
    #[serde(
        deserialize_with = "super::text",
        skip_serializing_if = "compact::blank"
    )]
    pub reason: String,
    #[serde(skip_serializing_if = "compact::no_items")]
    pub headers: Vec<Field>,
    #[serde(
        deserialize_with = "super::text",
        skip_serializing_if = "compact::blank"
    )]
    pub body: String,
    /// `body` là base64 vì nội dung không phải là chữ.
    #[serde(skip_serializing_if = "compact::off")]
    pub base64: bool,
    /// Chỉ giữ phần đầu của body vì quá dài.
    #[serde(skip_serializing_if = "compact::off")]
    pub cut: bool,
    /// `json`, `xml`, `html`, `text`. Trống là tự đoán theo header.
    #[serde(skip_serializing_if = "compact::blank")]
    pub language: String,
}

/// So một response với ví dụ lỏng hay chặt tới đâu.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct CompareRules {
    /// Những chỗ không so: `$.items[*].id` trong body, `header:X-Plan`, hoặc `status`.
    #[serde(skip_serializing_if = "compact::no_items")]
    pub ignored: Vec<String>,
    /// Mảng đổi thứ tự thì vẫn là giống nhau.
    #[serde(skip_serializing_if = "compact::off")]
    pub any_order: bool,
    /// Phần tử của mảng được ghép theo trường này. Trống thì ghép theo độ giống nhau.
    #[serde(skip_serializing_if = "compact::blank")]
    pub key: String,
    /// Khóa của object đổi thứ tự cũng là khác nhau.
    #[serde(skip_serializing_if = "compact::off")]
    pub key_order: bool,
}
