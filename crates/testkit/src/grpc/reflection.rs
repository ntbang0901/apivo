//! Service reflection, đọc câu hỏi và trả lời bằng đúng định nghĩa công bố của gRPC.

use prost_reflect::{DynamicMessage, Value, prost::Message};
use prost_types::{
    FileDescriptorProto, FileDescriptorSet, MethodDescriptorProto, ServiceDescriptorProto,
};
use s1post_grpc::{Schema, Sources};

use super::{Reflect, State};

const V1: &str = include_str!("../../grpc/reflection/v1/reflection.proto");

struct Published;

impl Sources for Published {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        (path == "reflection.proto").then(|| V1.as_bytes().to_vec())
    }
}

/// `Some("v1")` hay `Some("v1alpha")` khi đường dẫn là method reflection.
pub(super) fn version(path: &str) -> Option<&str> {
    let rest = path.strip_prefix("/grpc.reflection.")?;
    let version = rest.strip_suffix(".ServerReflection/ServerReflectionInfo")?;
    matches!(version, "v1" | "v1alpha").then_some(version)
}

/// Mã lỗi khi server này không cho hỏi.
pub(super) fn refusal(reflect: Reflect, version: &str, logged_in: bool) -> Option<u32> {
    match reflect {
        Reflect::Off => Some(12),
        Reflect::OnlyAlpha if version == "v1" => Some(12),
        Reflect::NeedsLogin if !logged_in => Some(16),
        _ => None,
    }
}

/// File viết bằng editions, thứ app chưa đọc được.
fn editions() -> FileDescriptorProto {
    FileDescriptorProto {
        name: Some("next/later.proto".into()),
        package: Some("next".into()),
        syntax: Some("editions".into()),
        service: vec![ServiceDescriptorProto {
            name: Some("Later".into()),
            method: vec![MethodDescriptorProto {
                name: Some("Do".into()),
                ..MethodDescriptorProto::default()
            }],
            ..ServiceDescriptorProto::default()
        }],
        ..FileDescriptorProto::default()
    }
}

pub(super) fn answer(state: &State, question: &[u8]) -> Vec<u8> {
    let types = Schema::compile(&Published, &["reflection.proto".to_owned()], &[])
        .expect("reflection.proto biên dịch được");
    let kind = |name: &str| {
        let name = format!("grpc.reflection.v1.{name}");
        types.message(&name).expect("kiểu của reflection")
    };
    let make = |name: &str, field: &str, value: Value| {
        let mut message = DynamicMessage::new(kind(name));
        message.set_field_by_name(field, value);
        message
    };
    let asked = DynamicMessage::decode(kind("ServerReflectionRequest"), question)
        .expect("câu hỏi đọc được");
    let text = |field: &str| {
        let value = asked
            .has_field_by_name(field)
            .then(|| asked.get_field_by_name(field))?;
        value?.as_str().map(str::to_owned)
    };
    let set = state.schema.to_set();
    let mut files = FileDescriptorSet::decode(set.as_slice())
        .expect("mô tả đọc được")
        .file;
    if state.setup.reflect == Reflect::Editions {
        files.push(editions());
    }
    let found = |file: Option<&FileDescriptorProto>| match file {
        Some(file) => {
            let data = Value::Bytes(file.encode_to_vec().into());
            let listed = make(
                "FileDescriptorResponse",
                "file_descriptor_proto",
                Value::List(vec![data]),
            );
            ("file_descriptor_response", Value::Message(listed))
        }
        None => {
            let error = make(
                "ErrorResponse",
                "error_message",
                Value::String("không có".into()),
            );
            ("error_response", Value::Message(error))
        }
    };
    let (field, value) = if text("list_services").is_some() {
        let services = files.iter().flat_map(|file| {
            let package = file.package();
            file.service
                .iter()
                .map(move |service| format!("{package}.{}", service.name()))
        });
        let listed = services
            .chain(["grpc.reflection.v1.ServerReflection".to_owned()])
            .map(|name| Value::Message(make("ServiceResponse", "name", Value::String(name))))
            .collect();
        let listed = make("ListServiceResponse", "service", Value::List(listed));
        ("list_services_response", Value::Message(listed))
    } else if let Some(symbol) = text("file_containing_symbol") {
        found(files.iter().find(|file| {
            let package = file.package();
            let mut services = file.service.iter();
            services.any(|service| symbol == format!("{package}.{}", service.name()))
        }))
    } else {
        let name = text("file_by_filename").unwrap_or_default();
        found(files.iter().find(|file| file.name() == name))
    };
    make("ServerReflectionResponse", field, value).encode_to_vec()
}
