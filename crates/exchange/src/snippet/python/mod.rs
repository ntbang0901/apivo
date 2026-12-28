pub(super) mod http_client;
pub(super) mod httpx;
pub(super) mod requests;

use super::{
    code::Code,
    quote::{by_line, python as text},
    request::{PartContent, SnippetPart},
};

/// A long string is written one substring per line, which Python joins. Turned into bytes because the standard library
/// encodes strings as Latin-1.
fn encoded(value: &str, code: &Code) -> String {
    let lines = by_line(value, text);
    if lines.len() > 1 {
        code.rows("(", &lines, "", ").encode()")
    } else {
        format!("{}.encode()", lines.concat())
    }
}

/// The library encodes headers, name and password as Latin-1, so other characters must be turned into bytes.
fn latin(value: &str) -> String {
    let encode = if value.is_ascii() { "" } else { ".encode()" };
    format!("{}{encode}", text(value))
}

/// The `files` argument. A text part has None as its file name.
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
