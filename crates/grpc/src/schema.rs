//! Định nghĩa protobuf đã nạp: lấy từ file .proto, file `.protoset` hay reflection.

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
    /// Service không dùng được vì file khai nó hỏng hoặc viết bằng editions.
    unusable: Vec<Problem>,
}

/// Một chỗ sai trong định nghĩa.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "GrpcProblem")]
pub struct Problem {
    /// Trống khi không quy được về file nào.
    pub file: String,
    pub line: Option<u32>,
    pub column: Option<u32>,
    pub text: String,
    /// Tên file được import mà không tìm thấy.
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
    /// `gói.Service/Method`, đúng như đi trên dây và như ghi trong file request.
    pub path: String,
    pub comment: String,
    pub kind: MethodKind,
    pub input: String,
    pub output: String,
    pub deprecated: bool,
}

/// Người dùng hay gõ `gói.Service.Method`; trên dây là `gói.Service/Method`.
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

    /// Những service khai trong định nghĩa mà không nạp được.
    pub fn unusable(&self) -> &[Problem] {
        &self.unusable
    }

    /// Cả bộ ở dạng `FileDescriptorSet`, để cất lại và đọc bằng [`Schema::from_set`].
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

/// Chú thích ngay trên khai báo, hoặc cuối dòng khi phía trên trống.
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
