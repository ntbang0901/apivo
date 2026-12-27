//! Kết quả của một lời gọi: mã, câu của server và chi tiết lỗi.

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
    ("OK", "Thành công."),
    ("CANCELLED", "Lời gọi bị hủy, thường do phía gọi."),
    (
        "UNKNOWN",
        "Lỗi không rõ, thường là server ném ngoại lệ không đặt mã.",
    ),
    (
        "INVALID_ARGUMENT",
        "Dữ liệu gửi lên sai, dù hệ thống đang ở trạng thái nào.",
    ),
    ("DEADLINE_EXCEEDED", "Quá hạn trước khi xong việc."),
    ("NOT_FOUND", "Không tìm thấy thứ được hỏi."),
    ("ALREADY_EXISTS", "Thứ định tạo đã có rồi."),
    ("PERMISSION_DENIED", "Đã biết là ai nhưng không được phép."),
    (
        "RESOURCE_EXHAUSTED",
        "Hết hạn mức, hết chỗ, hoặc tin quá lớn.",
    ),
    (
        "FAILED_PRECONDITION",
        "Hệ thống chưa ở trạng thái cho phép làm việc này.",
    ),
    (
        "ABORTED",
        "Bị dừng vì tranh chấp, thường nên làm lại cả chuỗi việc.",
    ),
    ("OUT_OF_RANGE", "Vượt ra ngoài tầm cho phép."),
    ("UNIMPLEMENTED", "Server không có method này hoặc chưa bật."),
    ("INTERNAL", "Lỗi bên trong server hoặc giao thức."),
    (
        "UNAVAILABLE",
        "Dịch vụ tạm thời không dùng được, thử lại sau được.",
    ),
    ("DATA_LOSS", "Mất hoặc hỏng dữ liệu không lấy lại được."),
    (
        "UNAUTHENTICATED",
        "Chưa đăng nhập hoặc thông tin đăng nhập sai.",
    ),
];

pub fn name(code: u32) -> &'static str {
    CODES.get(code as usize).map_or("UNKNOWN", |(name, _)| name)
}

pub fn explain(code: u32) -> &'static str {
    CODES
        .get(code as usize)
        .map_or("Mã này không có trong đặc tả gRPC.", |(_, text)| text)
}

/// Trả lời không có `grpc-status` thì suy từ mã HTTP, theo bảng trong đặc tả.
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

/// Mã và câu lỗi nằm trong một bộ header hoặc trailer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reported {
    pub code: u32,
    pub message: String,
    /// `grpc-status-details-bin` đã giải base64.
    pub details: Vec<u8>,
}

/// `None` khi bộ header này không mang `grpc-status`.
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
    /// Tên đầy đủ của kiểu, ví dụ `google.rpc.BadRequest`.
    pub kind: String,
    /// Nội dung dạng JSON; base64 khi không biết kiểu.
    pub json: String,
}

/// Đọc `google.rpc.Status` trong `grpc-status-details-bin`. Kiểu của chi tiết được tìm trong các kiểu
/// lỗi chuẩn của Google, rồi trong định nghĩa đang dùng.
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

/// Các kiểu lỗi của `google.rpc`, từ bản .proto kèm theo.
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
