//! Reflection service: reads the question and answers using the published gRPC definitions.

use prost_reflect::{DynamicMessage, MessageDescriptor, Value, prost::Message};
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

/// `Some("v1")` or `Some("v1alpha")` when the path is a reflection method.
pub(super) fn version(path: &str) -> Option<&str> {
    let rest = path.strip_prefix("/grpc.reflection.")?;
    let version = rest.strip_suffix(".ServerReflection/ServerReflectionInfo")?;
    matches!(version, "v1" | "v1alpha").then_some(version)
}

/// Error code when this server does not allow asking.
pub(super) fn refusal(reflect: Reflect, version: &str, logged_in: bool) -> Option<u32> {
    match reflect {
        Reflect::Off => Some(12),
        Reflect::OnlyAlpha if version == "v1" => Some(12),
        Reflect::NeedsLogin if !logged_in => Some(16),
        _ => None,
    }
}

/// A file written with editions, which the app cannot read yet.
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

/// The types in the published `reflection.proto`.
struct Types(Schema);

impl Types {
    fn new() -> Self {
        let files = ["reflection.proto".to_owned()];
        Self(Schema::compile(&Published, &files, &[]).expect("reflection.proto compiles"))
    }

    fn kind(&self, name: &str) -> MessageDescriptor {
        let name = format!("grpc.reflection.v1.{name}");
        self.0.message(&name).expect("a reflection type")
    }

    fn make(&self, name: &str, field: &str, value: Value) -> DynamicMessage {
        let mut message = DynamicMessage::new(self.kind(name));
        message.set_field_by_name(field, value);
        message
    }

    /// A `ServerReflectionResponse` with only the field `field`.
    fn response(&self, field: &str, value: DynamicMessage) -> Vec<u8> {
        self.make("ServerReflectionResponse", field, Value::Message(value))
            .encode_to_vec()
    }

    fn services(&self, files: &[FileDescriptorProto]) -> Vec<u8> {
        let services = files.iter().flat_map(|file| {
            let package = file.package();
            file.service
                .iter()
                .map(move |service| format!("{package}.{}", service.name()))
        });
        let listed = services
            .chain(["grpc.reflection.v1.ServerReflection".to_owned()])
            .map(|name| Value::Message(self.make("ServiceResponse", "name", Value::String(name))))
            .collect();
        let listed = self.make("ListServiceResponse", "service", Value::List(listed));
        self.response("list_services_response", listed)
    }

    fn files<'a>(&self, files: impl IntoIterator<Item = &'a FileDescriptorProto>) -> Vec<u8> {
        let data = files
            .into_iter()
            .map(|file| Value::Bytes(file.encode_to_vec().into()))
            .collect();
        let listed = self.make(
            "FileDescriptorResponse",
            "file_descriptor_proto",
            Value::List(data),
        );
        self.response("file_descriptor_response", listed)
    }
}

fn descriptors(schema: &Schema) -> Vec<FileDescriptorProto> {
    let set = schema.to_set();
    FileDescriptorSet::decode(set.as_slice())
        .expect("readable descriptors")
        .file
}

/// The answer to the list of services, and one answer carrying every file at once.
pub(super) fn everything(schema: &Schema) -> (Vec<u8>, Vec<u8>) {
    let (types, files) = (Types::new(), descriptors(schema));
    (types.services(&files), types.files(&files))
}

pub(super) fn answer(state: &State, question: &[u8]) -> Vec<u8> {
    let types = Types::new();
    let asked = DynamicMessage::decode(types.kind("ServerReflectionRequest"), question)
        .expect("readable question");
    let text = |field: &str| {
        let value = asked
            .has_field_by_name(field)
            .then(|| asked.get_field_by_name(field))?;
        value?.as_str().map(str::to_owned)
    };
    let mut files = descriptors(&state.schema);
    if state.setup.reflect == Reflect::Editions {
        files.push(editions());
    }
    let found = |file: Option<&FileDescriptorProto>| match file {
        Some(file) => types.files([file]),
        None => {
            let message = Value::String("not found".into());
            let error = types.make("ErrorResponse", "error_message", message);
            types.response("error_response", error)
        }
    };
    if text("list_services").is_some() {
        types.services(&files)
    } else if let Some(symbol) = text("file_containing_symbol") {
        found(files.iter().find(|file| {
            let package = file.package();
            let mut services = file.service.iter();
            services.any(|service| symbol == format!("{package}.{}", service.name()))
        }))
    } else {
        let name = text("file_by_filename").unwrap_or_default();
        found(files.iter().find(|file| file.name() == name))
    }
}
