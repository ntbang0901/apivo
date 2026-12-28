//! Prebuilt bodies for libraries that cannot build them.

use percent_encoding::{AsciiSet, CONTROLS, NON_ALPHANUMERIC, utf8_percent_encode};

use super::request::{PartContent, SnippetPart};

const FIELD: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'*');

/// An encoded form. `{{name}}` stays for the reader to replace.
pub(super) fn encoded(fields: &[(String, String)]) -> String {
    let field = |(name, value): &(String, String)| format!("{}={}", encode(name), encode(value));
    fields.iter().map(field).collect::<Vec<_>>().join("&")
}

pub(super) fn encode(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        let Some(len) = rest[start..].find("}}").map(|at| at + 2) else {
            break;
        };
        out.extend(utf8_percent_encode(&rest[..start], FIELD));
        out += &rest[start..start + len];
        rest = &rest[start + len..];
    }
    out.extend(utf8_percent_encode(rest, FIELD));
    out
}

/// Libraries that read URLs strictly by RFC 3986 fail on these characters, while the engine and browsers send them
/// as is. Servers read the same thing.
const LOOSE: &AsciiSet = &CONTROLS
    .add(b'[')
    .add(b']')
    .add(b'|')
    .add(b'^')
    .add(b'"')
    .add(b'<')
    .add(b'>')
    .add(b'\\')
    .add(b'`');

pub(super) fn strict_url(url: &str) -> String {
    let start = url.find("://").map_or(0, |at| at + 3);
    let end = url[start..]
        .find(['/', '?'])
        .map_or(url.len(), |at| start + at);
    let (origin, rest) = url.split_at(end);
    format!("{origin}{}", utf8_percent_encode(rest, LOOSE))
}

/// One segment of a multipart body. Adjacent text segments are already merged.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Segment {
    Text(String),
    File(String),
}

pub(super) struct Multipart {
    pub content_type: String,
    pub segments: Vec<Segment>,
}

pub(super) fn multipart(parts: &[SnippetPart]) -> Multipart {
    let boundary = boundary(parts);
    let mut segments = vec![];
    let mut text = String::new();
    for part in parts {
        text += &format!("--{boundary}\r\n{}\r\n\r\n", head(part));
        match &part.content {
            PartContent::Text(value) => text += value,
            PartContent::File { path, .. } => {
                segments.push(Segment::Text(std::mem::take(&mut text)));
                segments.push(Segment::File(path.clone()));
            }
        }
        text += "\r\n";
    }
    text += &format!("--{boundary}--\r\n");
    segments.push(Segment::Text(text));
    Multipart {
        content_type: format!("multipart/form-data; boundary={boundary}"),
        segments,
    }
}

fn head(part: &SnippetPart) -> String {
    let mut head = format!(
        "Content-Disposition: form-data; name=\"{}\"",
        quoted(&part.name)
    );
    if let PartContent::File { name, .. } = &part.content {
        head += &format!("; filename=\"{}\"", quoted(name));
    }
    if let Some(kind) = &part.content_type {
        head += &format!("\r\nContent-Type: {}", kind.replace(['\r', '\n'], " "));
    }
    head
}

/// Quotes and line breaks in a name would break the header, so escape them as browsers do.
pub(super) fn quoted(text: &str) -> String {
    text.replace('"', "%22")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

/// Fixed so the code does not change on every view, and unlikely to appear in the form's content.
fn boundary(parts: &[SnippetPart]) -> String {
    let taken = |boundary: &str| {
        parts.iter().any(|part| match &part.content {
            PartContent::Text(text) => text.contains(boundary),
            PartContent::File { .. } => false,
        })
    };
    let mut boundary = "----s1postForm8fK2pQx7Lz".to_owned();
    while taken(&boundary) {
        boundary.push('x');
    }
    boundary
}
