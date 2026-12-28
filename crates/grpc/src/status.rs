//! The outcome of a call: code, server message and error details.

use std::sync::OnceLock;

use percent_encoding::percent_decode_str;
use prost_reflect::{DynamicMessage, Value};

use crate::{Schema, Sources, json};

pub const OK: u32 = 0;
pub const CANCELLED: u32 = 1;
pub const UNKNOWN: u32 = 2;
pub const DEADLINE_EXCEEDED: u32 = 4;
pub const PERMISSION_DENIED: u32 = 7;
pub const RESOURCE_EXHAUSTED: u32 = 8;
pub const UNIMPLEMENTED: u32 = 12;
pub const INTERNAL: u32 = 13;
pub const UNAVAILABLE: u32 = 14;
pub const UNAUTHENTICATED: u32 = 16;

const CODES: [(&str, &str); 17] = [
    ("OK", "Success."),
    ("CANCELLED", "The call was canceled, usually by the caller."),
    (
        "UNKNOWN",
        "Unknown error, usually a server exception without a code.",
    ),
    (
        "INVALID_ARGUMENT",
        "The request data is invalid, regardless of the system state.",
    ),
    (
        "DEADLINE_EXCEEDED",
        "The deadline passed before the call finished.",
    ),
    ("NOT_FOUND", "The requested resource was not found."),
    ("ALREADY_EXISTS", "The resource to create already exists."),
    (
        "PERMISSION_DENIED",
        "The caller is authenticated but not permitted to do this.",
    ),
    (
        "RESOURCE_EXHAUSTED",
        "A quota was exhausted, storage ran out, or the message is too large.",
    ),
    (
        "FAILED_PRECONDITION",
        "The system is not in a state that allows this.",
    ),
    (
        "ABORTED",
        "Aborted because of a conflict; usually the whole sequence should be retried.",
    ),
    ("OUT_OF_RANGE", "The value is outside the allowed range."),
    (
        "UNIMPLEMENTED",
        "The server does not have this method or has not enabled it.",
    ),
    ("INTERNAL", "An internal server or protocol error."),
    (
        "UNAVAILABLE",
        "The service is temporarily unavailable; retrying later may work.",
    ),
    ("DATA_LOSS", "Data was lost or corrupted beyond recovery."),
    (
        "UNAUTHENTICATED",
        "The request is not authenticated, or its credentials are invalid.",
    ),
];

pub fn name(code: u32) -> &'static str {
    CODES.get(code as usize).map_or("UNKNOWN", |(name, _)| name)
}

pub fn explain(code: u32) -> &'static str {
    CODES.get(code as usize).map_or(
        "This code is not in the gRPC specification.",
        |(_, text)| text,
    )
}

/// A response without `grpc-status` gets one derived from the HTTP status, by the table in the specification.
pub fn from_http(status: u16) -> u32 {
    match status {
        400 => INTERNAL,
        401 => UNAUTHENTICATED,
        403 => PERMISSION_DENIED,
        404 => UNIMPLEMENTED,
        429 | 502..=504 => UNAVAILABLE,
        _ => UNKNOWN,
    }
}

/// The code and message found in a set of headers or trailers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reported {
    pub code: u32,
    pub message: String,
    /// `grpc-status-details-bin`, base64 decoded.
    pub details: Vec<u8>,
}

/// `None` when the headers carry no `grpc-status`.
pub fn read<'a>(headers: impl IntoIterator<Item = (&'a str, &'a str)>) -> Option<Reported> {
    let mut code = None;
    let mut message = String::new();
    let mut details = vec![];
    for (name, value) in headers {
        match name.to_ascii_lowercase().as_str() {
            "grpc-status" => code = Some(value.trim().parse().unwrap_or(UNKNOWN)),
            "grpc-message" => message = percent_decode_str(value).decode_utf8_lossy().into_owned(),
            "grpc-status-details-bin" => {
                details = json::decode_base64(value.trim()).unwrap_or_default();
            }
            _ => {}
        }
    }
    Some(Reported {
        code: code?,
        message,
        details,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Detail {
    /// The full type name, such as `google.rpc.BadRequest`.
    pub kind: String,
    /// The content as JSON; base64 when the type is unknown.
    pub json: String,
}

/// Reads `google.rpc.Status` in `grpc-status-details-bin`. The type of each detail is looked up among Google's
/// standard error types, then in the definitions in use.
pub fn details(data: &[u8], schema: Option<&Schema>) -> Vec<Detail> {
    let standard = standard();
    let status = standard.message("google.rpc.Status");
    let Some(Ok(status)) = status.map(|kind| DynamicMessage::decode(kind, data)) else {
        return vec![];
    };
    let listed = status.get_field_by_name("details");
    let listed = listed
        .as_deref()
        .and_then(Value::as_list)
        .unwrap_or_default();
    listed
        .iter()
        .filter_map(Value::as_message)
        .map(|any| detail(any, [Some(standard), schema]))
        .collect()
}

fn detail(any: &DynamicMessage, known: [Option<&Schema>; 2]) -> Detail {
    let text = |name: &str| any.get_field_by_name(name);
    let url = text("type_url");
    let url = url.as_deref().and_then(Value::as_str).unwrap_or_default();
    let data = text("value");
    let data = data
        .as_deref()
        .and_then(Value::as_bytes)
        .cloned()
        .unwrap_or_default();
    let kind = url.rsplit('/').next().unwrap_or(url).to_owned();
    let options = json::Options::default();
    let json = known
        .into_iter()
        .flatten()
        .find_map(|schema| schema.message(&kind))
        .and_then(|found| json::write(&found, &data, options).ok())
        .map(|written| written.text);
    Detail {
        json: json.unwrap_or_else(|| {
            use base64::Engine;
            base64::engine::general_purpose::STANDARD.encode(&data)
        }),
        kind,
    }
}

/// The error types of `google.rpc`, from the bundled .proto files.
fn standard() -> &'static Schema {
    static STANDARD: OnceLock<Schema> = OnceLock::new();
    STANDARD.get_or_init(|| {
        struct Root;
        impl Sources for Root {
            fn read(&self, path: &str) -> Option<Vec<u8>> {
                let text = "syntax = \"proto3\";\nimport \"google/rpc/status.proto\";\nimport \"google/rpc/error_details.proto\";\n";
                (path == "status_types.proto").then(|| text.into())
            }
        }
        Schema::compile(&Root, &["status_types.proto".to_owned()], &[]).unwrap_or_default()
    })
}
