//! Hình dạng của từng phần tử, dùng chung cho file YAML và cho giao diện.

mod environment;
mod example;
mod group;
mod grpc;
mod link;
mod request;
mod run;
mod settings;
mod socket;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::compact;

pub use environment::{EnvironmentDoc, VariableDoc};
pub use example::{CompareRules, ExampleDoc, ExampleRequest, ExampleResponse};
pub use group::{CollectionDoc, FolderDoc};
pub use grpc::{GroupGrpc, GrpcDefinition, GrpcDoc, GrpcMessage, GrpcOptions};
pub use link::{LinkDoc, LinkPart};
pub use request::{BodyDoc, BodyKind, PartDoc, PartKind, RequestDoc, SavedBody};
pub use run::{RunBodies, RunConfig, RunCookies, RunStop, picked_by_tags};
pub use s1post_inspect::payload::PayloadKind;
pub use settings::{HttpChoice, SendSettings};
pub use socket::{SavedMessage, SocketConnection, SocketMessage, WebSocketDoc};

/// Một phần tử của workspace.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Doc {
    Collection(CollectionDoc),
    Folder(FolderDoc),
    Request(Box<RequestDoc>),
    Environment(EnvironmentDoc),
    #[serde(rename = "websocket")]
    WebSocket(Box<WebSocketDoc>),
    Grpc(Box<GrpcDoc>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Collection,
    Folder,
    Request,
    Environment,
    #[serde(rename = "websocket")]
    WebSocket,
    Grpc,
}

impl Kind {
    /// Lá nằm trong collection: thứ người dùng gửi đi hay nối tới.
    pub fn is_item(self) -> bool {
        match self {
            Self::Request => true,
            Self::WebSocket | Self::Grpc => true,
            Self::Collection | Self::Folder | Self::Environment => false,
        }
    }

    /// Thư mục trong cây.
    pub fn is_group(self) -> bool {
        matches!(self, Self::Collection | Self::Folder)
    }

    /// Tên loại như người dùng đọc.
    pub fn title(self) -> &'static str {
        match self {
            Self::Collection => "collection",
            Self::Folder => "folder",
            Self::Request => "request",
            Self::Environment => "environment",
            Self::WebSocket => "WebSocket",
            Self::Grpc => "gRPC",
        }
    }
}

/// Phần mà mọi loại mục có địa chỉ đều mang, để nơi chỉ cần phần này không phải kể tên từng loại.
#[derive(Clone, Copy, Debug)]
pub struct Common<'a> {
    pub url: &'a str,
    pub params: &'a [Field],
    pub path_params: &'a [Field],
    pub headers: &'a [Field],
    pub auth: Option<&'a AuthDoc>,
    pub settings: &'a SendSettings,
    pub tags: &'a [String],
    pub description: &'a str,
}

/// Như [`Common`], để sửa.
#[derive(Debug)]
pub struct CommonMut<'a> {
    pub url: &'a mut String,
    /// `None` với loại mục không có bảng tham số.
    pub params: Option<&'a mut Vec<Field>>,
    pub path_params: Option<&'a mut Vec<Field>>,
    pub headers: &'a mut Vec<Field>,
    pub auth: &'a mut Option<AuthDoc>,
    pub settings: &'a mut SendSettings,
    pub tags: &'a mut Vec<String>,
    pub description: &'a mut String,
}

impl Doc {
    pub fn kind(&self) -> Kind {
        match self {
            Self::Collection(_) => Kind::Collection,
            Self::Folder(_) => Kind::Folder,
            Self::Request(_) => Kind::Request,
            Self::Environment(_) => Kind::Environment,
            Self::WebSocket(_) => Kind::WebSocket,
            Self::Grpc(_) => Kind::Grpc,
        }
    }

    /// `None` với thứ không có địa chỉ: collection, folder và environment.
    pub fn common(&self) -> Option<Common<'_>> {
        macro_rules! common {
            ($doc:ident) => {
                Common {
                    url: &$doc.url,
                    params: &$doc.params,
                    path_params: &$doc.path_params,
                    headers: &$doc.headers,
                    auth: $doc.auth.as_ref(),
                    settings: &$doc.settings,
                    tags: &$doc.tags,
                    description: &$doc.description,
                }
            };
        }
        match self {
            Self::Request(doc) => Some(common!(doc)),
            Self::WebSocket(doc) => Some(common!(doc)),
            Self::Grpc(doc) => Some(Common {
                url: &doc.url,
                params: &[],
                path_params: &[],
                headers: &doc.metadata,
                auth: doc.auth.as_ref(),
                settings: &doc.settings,
                tags: &doc.tags,
                description: &doc.description,
            }),
            Self::Collection(_) | Self::Folder(_) | Self::Environment(_) => None,
        }
    }

    pub fn common_mut(&mut self) -> Option<CommonMut<'_>> {
        macro_rules! common {
            ($doc:ident) => {
                CommonMut {
                    url: &mut $doc.url,
                    params: Some(&mut $doc.params),
                    path_params: Some(&mut $doc.path_params),
                    headers: &mut $doc.headers,
                    auth: &mut $doc.auth,
                    settings: &mut $doc.settings,
                    tags: &mut $doc.tags,
                    description: &mut $doc.description,
                }
            };
        }
        match self {
            Self::Request(doc) => Some(common!(doc)),
            Self::WebSocket(doc) => Some(common!(doc)),
            Self::Grpc(doc) => Some(CommonMut {
                url: &mut doc.url,
                params: None,
                path_params: None,
                headers: &mut doc.metadata,
                auth: &mut doc.auth,
                settings: &mut doc.settings,
                tags: &mut doc.tags,
                description: &mut doc.description,
            }),
            Self::Collection(_) | Self::Folder(_) | Self::Environment(_) => None,
        }
    }

    /// Request GET mang phần chung của mục, cho những việc chỉ cần phần đó. Request thì là chính nó.
    pub fn as_request(&self) -> Option<RequestDoc> {
        if let Self::Request(doc) = self {
            return Some(doc.as_ref().clone());
        }
        let common = self.common()?;
        Some(RequestDoc {
            name: self.name().to_owned(),
            url: common.url.to_owned(),
            params: common.params.to_vec(),
            path_params: common.path_params.to_vec(),
            headers: common.headers.to_vec(),
            auth: common.auth.cloned(),
            settings: common.settings.clone(),
            tags: common.tags.to_vec(),
            description: common.description.to_owned(),
            ..RequestDoc::default()
        })
    }

    /// Nhãn của phần tử. Environment không có nhãn.
    pub fn tags(&self) -> &[String] {
        match self {
            Self::Collection(doc) => &doc.tags,
            Self::Folder(doc) => &doc.tags,
            Self::Request(doc) => &doc.tags,
            Self::Environment(_) => &[],
            Self::WebSocket(doc) => &doc.tags,
            Self::Grpc(doc) => &doc.tags,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Collection(doc) => &doc.name,
            Self::Folder(doc) => &doc.name,
            Self::Request(doc) => &doc.name,
            Self::Environment(doc) => &doc.name,
            Self::WebSocket(doc) => &doc.name,
            Self::Grpc(doc) => &doc.name,
        }
    }

    pub fn set_name(&mut self, name: impl Into<String>) {
        *match self {
            Self::Collection(doc) => &mut doc.name,
            Self::Folder(doc) => &mut doc.name,
            Self::Request(doc) => &mut doc.name,
            Self::Environment(doc) => &mut doc.name,
            Self::WebSocket(doc) => &mut doc.name,
            Self::Grpc(doc) => &mut doc.name,
        } = name.into();
    }

    pub(crate) fn extra_mut(&mut self) -> &mut Map<String, Value> {
        match self {
            Self::Collection(doc) => &mut doc.extra,
            Self::Folder(doc) => &mut doc.extra,
            Self::Request(doc) => &mut doc.extra,
            Self::Environment(doc) => &mut doc.extra,
            Self::WebSocket(doc) => &mut doc.extra,
            Self::Grpc(doc) => &mut doc.extra,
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
