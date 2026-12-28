//! gRPC without network or files: the caller feeds bytes in, and this crate reads definitions, converts JSON
//! to and from protobuf, frames messages and reads the status. Both the real client and the mock server use it.

pub mod frame;
pub mod json;
pub mod reflection;
mod schema;
pub mod status;

pub use schema::{
    EnumShape, EnumValueShape, FieldShape, MessageShape, Method, MethodKind, Problem, Schema,
    Service, Shape, Sources, ValueShape, method_path,
};
