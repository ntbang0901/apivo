//! Loaded protobuf definitions: from .proto files, a `.protoset` file or reflection.

mod compile;
mod descriptors;
mod gather;
mod mistake;
mod sample;
pub(crate) mod shape;

use prost_reflect::{DescriptorPool, MessageDescriptor, MethodDescriptor};
use prost_types::FileDescriptorProto;
use serde::Serialize;
use ts_rs::TS;

pub use compile::Sources;
pub use shape::{EnumShape, EnumValueShape, FieldShape, MessageShape, Shape, ValueShape};
pub(crate) use shape::{declared, real_oneof, scalar};

#[derive(Clone, Debug, Default)]
pub struct Schema {
    pool: DescriptorPool,
    /// Services that cannot be used because their file is broken or uses editions.
    unusable: Vec<Problem>,
}

/// One mistake in the definitions.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "GrpcProblem")]
pub struct Problem {
    /// Empty when it cannot be tied to a file.
    pub file: String,
    pub line: Option<u32>,
    pub column: Option<u32>,
    pub text: String,
    /// The name of an imported file that was not found.
    pub missing: Option<String>,
}

impl Problem {
    pub fn about(file: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            file: file.into(),
            text: text.into(),
            ..Self::default()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "GrpcMethodKind")]
pub enum MethodKind {
    Unary,
    ServerStream,
    ClientStream,
    Bidi,
}

impl MethodKind {
    pub fn of(method: &MethodDescriptor) -> Self {
        match (method.is_client_streaming(), method.is_server_streaming()) {
            (false, false) => Self::Unary,
            (false, true) => Self::ServerStream,
            (true, false) => Self::ClientStream,
            (true, true) => Self::Bidi,
        }
    }

    pub fn client_streams(self) -> bool {
        matches!(self, Self::ClientStream | Self::Bidi)
    }

    pub fn server_streams(self) -> bool {
        matches!(self, Self::ServerStream | Self::Bidi)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "GrpcService")]
pub struct Service {
    pub name: String,
    pub comment: String,
    pub methods: Vec<Method>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "GrpcMethod")]
pub struct Method {
    /// `package.Service/Method`, exactly as on the wire and as written in the request file.
    pub path: String,
    pub comment: String,
    pub kind: MethodKind,
    pub input: String,
    pub output: String,
    pub deprecated: bool,
}

/// Users often type `package.Service.Method`; on the wire it is `package.Service/Method`.
pub fn method_path(typed: &str) -> String {
    let typed = typed.trim().trim_start_matches('/');
    match typed.rsplit_once('.') {
        Some((service, method)) if !typed.contains('/') => format!("{service}/{method}"),
        _ => typed.to_owned(),
    }
}

impl Schema {
    pub fn services(&self) -> Vec<Service> {
        let mut services: Vec<Service> = self
            .pool
            .services()
            .map(|service| Service {
                name: service.full_name().to_owned(),
                comment: comment(service.parent_file_descriptor_proto(), service.path()),
                methods: service
                    .methods()
                    .map(|method| describe_method(&method))
                    .collect(),
            })
            .collect();
        services.sort_by(|one, other| one.name.cmp(&other.name));
        services
    }

    pub fn method(&self, typed: &str) -> Option<MethodDescriptor> {
        let path = method_path(typed);
        let (service, method) = path.split_once('/')?;
        let service = self.pool.get_service_by_name(service)?;
        service.methods().find(|one| one.name() == method)
    }

    pub fn message(&self, name: &str) -> Option<MessageDescriptor> {
        self.pool.get_message_by_name(name)
    }

    /// Services declared in the definitions that could not be loaded.
    pub fn unusable(&self) -> &[Problem] {
        &self.unusable
    }

    /// The whole set as a `FileDescriptorSet`, to store and read again with [`Schema::from_set`].
    pub fn to_set(&self) -> Vec<u8> {
        self.pool.encode_to_vec()
    }
}

fn describe_method(method: &MethodDescriptor) -> Method {
    Method {
        path: format!("{}/{}", method.parent_service().full_name(), method.name()),
        comment: comment(
            method.parent_service().parent_file_descriptor_proto(),
            method.path(),
        ),
        kind: MethodKind::of(method),
        input: method.input().full_name().to_owned(),
        output: method.output().full_name().to_owned(),
        deprecated: method
            .method_descriptor_proto()
            .options
            .as_ref()
            .is_some_and(|options| options.deprecated()),
    }
}

/// The comment right above a declaration, or at the end of the line when there is nothing above.
fn comment(file: &FileDescriptorProto, path: &[i32]) -> String {
    let Some(info) = &file.source_code_info else {
        return String::new();
    };
    let Some(at) = info.location.iter().find(|at| at.path == path) else {
        return String::new();
    };
    let text = at
        .leading_comments
        .as_deref()
        .or(at.trailing_comments.as_deref())
        .unwrap_or_default();
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    lines.join("\n").trim().to_owned()
}
