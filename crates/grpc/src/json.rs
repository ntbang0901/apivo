//! JSON của protobuf, hai chiều. Tự viết thay vì dùng bản có sẵn của `prost-reflect` vì: lỗi phải chỉ
//! đúng dòng bằng tiếng Việt, cho chú thích và `bytes` dạng mảng số, giữ thứ tự trường theo .proto, sắp
//! khóa map, và một `Any` lạ không được làm hỏng cả tin.

mod any;
mod parse;
mod read;
mod scalar;
mod write;

pub use read::read;
pub use scalar::decode_base64;
pub use write::{Options, Written, undecoded, write};

/// Lỗi trong JSON người dùng viết. Dòng và cột đếm từ 1.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("dòng {line}, cột {column}: {text}")]
pub struct ReadError {
    pub line: u32,
    pub column: u32,
    pub text: String,
}
