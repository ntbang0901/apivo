//! gRPC không dính tới mạng hay file: nơi gọi đưa byte vào, crate này đọc định nghĩa, đổi JSON qua lại
//! với protobuf, đóng mở khung và đọc trạng thái. Client gọi thật và server giả đều dùng được.

pub mod frame;
pub mod json;
pub mod reflection;
mod schema;
pub mod status;

pub use schema::{
    EnumShape, EnumValueShape, FieldShape, MessageShape, Method, MethodKind, Problem, Schema,
    Service, Shape, Sources, ValueShape, method_path,
};
