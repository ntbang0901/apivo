//! The protobuf JSON mapping, both ways. Written here instead of using the one in `prost-reflect` because:
//! errors must point at the exact line, comments and `bytes` as number arrays are allowed, field order
//! follows the .proto, map keys are sorted, and an unknown `Any` must not break the whole message.

mod any;
mod parse;
mod read;
mod scalar;
mod write;

pub use read::read;
pub use scalar::decode_base64;
pub use write::{Options, Written, undecoded, write};

/// A mistake in the JSON the user wrote. Line and column count from 1.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("line {line}, column {column}: {text}")]
pub struct ReadError {
    pub line: u32,
    pub column: u32,
    pub text: String,
}
