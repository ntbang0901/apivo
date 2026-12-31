//! The shape of each kind of item, shared by the YAML files and the interface.

mod check;
mod dataset;
mod environment;
mod example;
mod group;
mod grpc;
mod link;
mod mock;
mod monitor;
mod preset;
mod request;
mod run;
mod settings;
mod socket;
mod spec;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::compact;

pub use apivo_inspect::payload::PayloadKind;
pub use check::CheckDoc;
pub(crate) use check::same_check;
pub use dataset::{
    ColumnKind, CsvOptions, DatasetDoc, JsonOptions, ReadOptions, SourceDoc, SourceKind, ViewDoc,
};
pub(crate) use environment::vault_reference;
pub use environment::{EnvironmentDoc, VariableDoc};
pub use example::{CompareRules, ExampleDoc, ExampleRequest, ExampleResponse};
pub use group::{CollectionDoc, FolderDoc};
pub use grpc::{GroupGrpc, GrpcDefinition, GrpcDoc, GrpcMessage, GrpcOptions};
pub use link::{LinkDoc, LinkPart};
pub use mock::{
    FaultEnd, MOCK_PORT, MockAddress, MockAnswers, MockDoc, MockFaults, MockFrom, MockHelper,
    MockMatch, MockMode, MockScenario, MockSourceKind,
};
pub use monitor::{AlertDoc, Missed, MonitorDoc, Schedule};
pub use preset::HeaderPreset;
pub use request::{BodyDoc, BodyKind, PartDoc, PartKind, RequestDoc, SavedBody};
pub use run::{
    RunBeyond, RunBodies, RunConfig, RunCookies, RunMock, RunRows, RunStop, picked_by_tags,
};
pub use settings::{HttpChoice, ProxyChoice, SendSettings, UrlRules};
pub use socket::{SavedMessage, SocketConnection, SocketMessage, WebSocketDoc};
pub(crate) use spec::join_marks;
pub use spec::{CollectionSpec, RequestSpec, SPEC_KEY, UNKNOWN_MARK};

/// One item of a workspace.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Doc {
    Collection(CollectionDoc),
    Folder(FolderDoc),
    Request(Box<RequestDoc>),
    Environment(EnvironmentDoc),
    Dataset(Box<DatasetDoc>),
    #[serde(rename = "websocket")]
    WebSocket(Box<WebSocketDoc>),
    Grpc(Box<GrpcDoc>),
    Mock(Box<MockDoc>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Collection,
    Folder,
    Request,
    Environment,
    Dataset,
    #[serde(rename = "websocket")]
    WebSocket,
    Grpc,
    Mock,
}

impl Kind {
    /// A leaf inside a collection: what the user sends or connects to.
    pub fn is_item(self) -> bool {
        match self {
            Self::Request => true,
            Self::WebSocket | Self::Grpc => true,
            Self::Collection | Self::Folder | Self::Environment | Self::Dataset | Self::Mock => {
                false
            }
        }
    }

    /// A folder in the tree.
    pub fn is_group(self) -> bool {
        matches!(self, Self::Collection | Self::Folder)
    }

    /// An item with a directory of its own on disk; the item's file sits in it under a fixed name.
    pub fn has_directory(self) -> bool {
        match self {
            Self::Collection | Self::Folder | Self::Mock => true,
            Self::Request | Self::Environment | Self::Dataset | Self::WebSocket | Self::Grpc => {
                false
            }
        }
    }

    /// Kind name as the user reads it.
    pub fn title(self) -> &'static str {
        match self {
            Self::Collection => "collection",
            Self::Folder => "folder",
            Self::Request => "request",
            Self::Environment => "environment",
            Self::Dataset => "dataset",
            Self::WebSocket => "WebSocket",
            Self::Grpc => "gRPC",
            Self::Mock => "mock",
        }
    }
}

/// The part every kind of item with an address carries, so code that only needs this part does not
/// have to name each kind.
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

/// Like [`Common`], for editing.
#[derive(Debug)]
pub struct CommonMut<'a> {
    pub url: &'a mut String,
    /// `None` for item kinds without a params table.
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
            Self::Dataset(_) => Kind::Dataset,
            Self::WebSocket(_) => Kind::WebSocket,
            Self::Grpc(_) => Kind::Grpc,
            Self::Mock(_) => Kind::Mock,
        }
    }

    /// `None` for things without an address: collections, folders, environments, datasets and
    /// mocks.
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
            Self::Collection(_)
            | Self::Folder(_)
            | Self::Environment(_)
            | Self::Dataset(_)
            | Self::Mock(_) => None,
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
            Self::Collection(_)
            | Self::Folder(_)
            | Self::Environment(_)
            | Self::Dataset(_)
            | Self::Mock(_) => None,
        }
    }

    /// A GET request carrying the item's common part, for work that only needs that part. A request
    /// is itself.
    pub fn as_request(&self) -> Option<RequestDoc> {
        if let Self::Request(doc) = self {
            return Some(doc.as_ref().clone());
        }
        let common = self.common()?;
        let mut headers = common.headers.to_vec();
        // Separately declared subprotocols replace the header of the same name, and get variables
        // replaced like headers.
        if let Self::WebSocket(doc) = self {
            const NAME: &str = "Sec-WebSocket-Protocol";
            let asked = doc.connection.protocols.iter().map(|one| one.trim());
            let asked: Vec<_> = asked.filter(|one| !one.is_empty()).collect();
            if !asked.is_empty() {
                headers.retain(|header| !header.name.trim().eq_ignore_ascii_case(NAME));
                headers.push(Field::new(NAME, asked.join(", ")));
            }
        }
        Some(RequestDoc {
            name: self.name().to_owned(),
            url: common.url.to_owned(),
            params: common.params.to_vec(),
            path_params: common.path_params.to_vec(),
            headers,
            auth: common.auth.cloned(),
            settings: common.settings.clone(),
            tags: common.tags.to_vec(),
            description: common.description.to_owned(),
            ..RequestDoc::default()
        })
    }

    /// The item's tags. Environments, datasets and mocks have none.
    pub fn tags(&self) -> &[String] {
        match self {
            Self::Collection(doc) => &doc.tags,
            Self::Folder(doc) => &doc.tags,
            Self::Request(doc) => &doc.tags,
            Self::Environment(_) | Self::Dataset(_) | Self::Mock(_) => &[],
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
            Self::Dataset(doc) => &doc.name,
            Self::WebSocket(doc) => &doc.name,
            Self::Grpc(doc) => &doc.name,
            Self::Mock(doc) => &doc.name,
        }
    }

    pub fn set_name(&mut self, name: impl Into<String>) {
        *match self {
            Self::Collection(doc) => &mut doc.name,
            Self::Folder(doc) => &mut doc.name,
            Self::Request(doc) => &mut doc.name,
            Self::Environment(doc) => &mut doc.name,
            Self::Dataset(doc) => &mut doc.name,
            Self::WebSocket(doc) => &mut doc.name,
            Self::Grpc(doc) => &mut doc.name,
            Self::Mock(doc) => &mut doc.name,
        } = name.into();
    }

    pub(crate) fn extra(&self) -> &Map<String, Value> {
        match self {
            Self::Collection(doc) => &doc.extra,
            Self::Folder(doc) => &doc.extra,
            Self::Request(doc) => &doc.extra,
            Self::Environment(doc) => &doc.extra,
            Self::WebSocket(doc) => &doc.extra,
            Self::Grpc(doc) => &doc.extra,
            Self::Mock(doc) => &doc.extra,
            Self::Dataset(doc) => &doc.extra,
        }
    }

    pub(crate) fn extra_mut(&mut self) -> &mut Map<String, Value> {
        match self {
            Self::Collection(doc) => &mut doc.extra,
            Self::Folder(doc) => &mut doc.extra,
            Self::Request(doc) => &mut doc.extra,
            Self::Environment(doc) => &mut doc.extra,
            Self::Dataset(doc) => &mut doc.extra,
            Self::WebSocket(doc) => &mut doc.extra,
            Self::Grpc(doc) => &mut doc.extra,
            Self::Mock(doc) => &mut doc.extra,
        }
    }
}

/// One row of a table: a param, a header or a form field.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct Field {
    #[serde(deserialize_with = "text")]
    pub name: String,
    /// `null` means a name only, like `?debug` without `=`.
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

/// Authorization type and its parameters, named as in the collection format.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct AuthDoc {
    /// `none` means deliberately no authorization. To use the parent's, leave this whole entry
    /// empty.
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

/// Accepts an empty row such as `name:`, which YAML reads as null.
fn text<'de, D: Deserializer<'de>>(source: D) -> Result<String, D::Error> {
    Ok(Option::deserialize(source)?.unwrap_or_default())
}
