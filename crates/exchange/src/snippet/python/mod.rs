pub(super) mod http_client;
pub(super) mod httpx;
pub(super) mod requests;

use super::{
    code::Code,
    quote::{by_line, python as text},
    request::{PartContent, SnippetPart},
};

/// Chuỗi dài viết mỗi dòng một chuỗi con, Python tự nối. Đổi ra byte vì thư viện chuẩn mã hóa chuỗi
/// bằng Latin-1.
fn encoded(value: &str, code: &Code) -> String {
    let lines = by_line(value, text);
    if lines.len() > 1 {
        code.rows("(", &lines, "", ").encode()")
    } else {
        format!("{}.encode()", lines.concat())
    }
}

/// Thư viện mã hóa header, tên và mật khẩu bằng Latin-1, nên chữ ngoài bảng mã đó phải tự đổi ra byte.
fn latin(value: &str) -> String {
    let encode = if value.is_ascii() { "" } else { ".encode()" };
    format!("{}{encode}", text(value))
}

/// Tham số `files`. Phần chữ mang tên file là None.
fn file_rows(parts: &[SnippetPart]) -> Vec<String> {
    let row = |part: &SnippetPart| {
        let kind = part.content_type.as_deref();
        let kind = kind.map_or(String::new(), |kind| format!(", {}", text(kind)));
        let content = match &part.content {
            PartContent::Text(value) => format!("None, {}", text(value)),
            PartContent::File { path, name, .. } => {
                format!("{}, open({}, 'rb')", text(name), text(path))
            }
        };
        format!("({}, ({content}{kind}))", text(&part.name))
    };
    parts.iter().map(row).collect()
}

fn seconds(millis: u32) -> f64 {
    f64::from(millis) / 1000.0
}
