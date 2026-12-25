use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use super::{BodyDoc, Field};
use crate::compact;

/// Một cặp request và response đã lưu làm mẫu.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ExampleDoc {
    pub id: String,
    #[serde(deserialize_with = "super::text")]
    pub name: String,
    #[serde(skip_serializing_if = "compact::none")]
    pub request: Option<ExampleRequest>,
    pub response: ExampleResponse,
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
    /// `json`, `xml`, `html`, `text`. Trống là tự đoán theo header.
    #[serde(skip_serializing_if = "compact::blank")]
    pub language: String,
}
