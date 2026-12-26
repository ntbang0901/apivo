//! Hình dạng của từng phần tử, dùng chung cho file YAML và cho giao diện.

mod dataset;
mod environment;
mod example;
mod group;
mod link;
mod request;
mod run;
mod settings;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::compact;

pub use dataset::{
    ColumnKind, CsvOptions, DatasetDoc, JsonOptions, ReadOptions, SourceDoc, SourceKind, ViewDoc,
};
pub use environment::{EnvironmentDoc, VariableDoc};
pub use example::{CompareRules, ExampleDoc, ExampleRequest, ExampleResponse};
pub use group::{CollectionDoc, FolderDoc};
pub use link::{LinkDoc, LinkPart};
pub use request::{BodyDoc, BodyKind, PartDoc, PartKind, RequestDoc, SavedBody};
pub use run::{RunBeyond, RunBodies, RunConfig, RunCookies, RunRows, RunStop, picked_by_tags};
pub use settings::{HttpChoice, SendSettings};

/// Một phần tử của workspace.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Doc {
    Collection(CollectionDoc),
    Folder(FolderDoc),
    Request(Box<RequestDoc>),
    Environment(EnvironmentDoc),
    Dataset(Box<DatasetDoc>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Collection,
    Folder,
    Request,
    Environment,
    Dataset,
}

impl Doc {
    pub fn kind(&self) -> Kind {
        match self {
            Self::Collection(_) => Kind::Collection,
            Self::Folder(_) => Kind::Folder,
            Self::Request(_) => Kind::Request,
            Self::Environment(_) => Kind::Environment,
            Self::Dataset(_) => Kind::Dataset,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Collection(doc) => &doc.name,
            Self::Folder(doc) => &doc.name,
            Self::Request(doc) => &doc.name,
            Self::Environment(doc) => &doc.name,
            Self::Dataset(doc) => &doc.name,
        }
    }

    pub fn set_name(&mut self, name: impl Into<String>) {
        *match self {
            Self::Collection(doc) => &mut doc.name,
            Self::Folder(doc) => &mut doc.name,
            Self::Request(doc) => &mut doc.name,
            Self::Environment(doc) => &mut doc.name,
            Self::Dataset(doc) => &mut doc.name,
        } = name.into();
    }

    pub(crate) fn extra_mut(&mut self) -> &mut Map<String, Value> {
        match self {
            Self::Collection(doc) => &mut doc.extra,
            Self::Folder(doc) => &mut doc.extra,
            Self::Request(doc) => &mut doc.extra,
            Self::Environment(doc) => &mut doc.extra,
            Self::Dataset(doc) => &mut doc.extra,
        }
    }
}

/// Một dòng trong bảng: param, header hoặc trường của form.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Field {
    #[serde(deserialize_with = "text")]
    pub name: String,
    /// `null` là chỉ có tên, như `?debug` không có dấu `=`.
    #[serde(skip_serializing_if = "compact::none")]
    pub value: Option<String>,
    #[serde(skip_serializing_if = "compact::blank")]
    pub description: String,
    #[serde(skip_serializing_if = "compact::on")]
    pub enabled: bool,
}

impl Default for Field {
    fn default() -> Self {
        Self {
            name: String::new(),
            value: None,
            description: String::new(),
            enabled: true,
        }
    }
}

impl Field {
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: Some(value.into()),
            ..Self::default()
        }
    }
}

/// Kiểu xác thực và các tham số của kiểu đó, đặt tên như Postman.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct AuthDoc {
    /// `none` là cố ý không xác thực. Muốn lấy của cấp cha thì để cả mục này trống.
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(flatten)]
    #[ts(flatten)]
    pub params: Map<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Scripts {
    #[serde(skip_serializing_if = "compact::blank")]
    pub before_request: String,
    #[serde(skip_serializing_if = "compact::blank")]
    pub after_response: String,
}

/// Nhận cả dòng để trống như `name:`, thứ mà YAML đọc thành null.
fn text<'de, D: Deserializer<'de>>(source: D) -> Result<String, D::Error> {
    Ok(Option::deserialize(source)?.unwrap_or_default())
}
