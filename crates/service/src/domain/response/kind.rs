//! Guesses content type from the server's declaration and the content itself.

use s1post_inspect::charset;
use serde::{Deserialize, Serialize, de::IgnoredAny};
use ts_rs::TS;

/// How to show content.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum ContentKind {
    Json,
    Xml,
    Html,
    JavaScript,
    Css,
    Yaml,
    GraphQl,
    /// TSV too.
    Csv,
    MsgPack,
    /// `text/event-stream`.
    Events,
    #[default]
    Text,
    Image,
    Audio,
    Video,
    Pdf,
    Binary,
}

impl ContentKind {
    /// Follows the declared content type. When generic or clearly wrong, look at the content.
    pub fn guess(mime: &str, body: &[u8]) -> Self {
        let Some(declared) = Self::declared(mime) else {
            return Self::sniff(mime, body);
        };
        let body = without_mark(body);
        let start = body.trim_ascii_start().first();
        match (declared, start) {
            (Self::Json, Some(b'<')) => Self::sniff(mime, body),
            (Self::MsgPack | Self::Json, _) => declared,
            (_, Some(b'{' | b'[')) if is_json(body) => Self::Json,
            // A server error page often carries the declaration of the file the user asked for.
            (Self::Image | Self::Audio | Self::Video | Self::Pdf, Some(b'<')) if is_page(body) => {
                Self::Html
            }
            _ => declared,
        }
    }

    /// `None` when the declaration says nothing.
    fn declared(mime: &str) -> Option<Self> {
        let (kind, detail) = mime.split_once('/')?;
        let detail = detail.strip_prefix("x-").unwrap_or(detail);
        let ends = |suffix: &str| detail == suffix || detail.ends_with(&format!("+{suffix}"));
        Some(match kind {
            "image" if detail != "svg+xml" => Self::Image,
            "audio" => Self::Audio,
            "video" => Self::Video,
            _ if detail.ends_with("json") || detail == "jsonl" => Self::Json,
            _ if detail == "html" || detail == "xhtml+xml" => Self::Html,
            _ if ends("xml") => Self::Xml,
            _ if detail.contains("javascript") || detail == "ecmascript" => Self::JavaScript,
            _ if detail == "css" => Self::Css,
            _ if detail == "pdf" => Self::Pdf,
            _ if ends("yaml") => Self::Yaml,
            _ if detail == "graphql" => Self::GraphQl,
            _ if detail == "csv" || detail == "tab-separated-values" => Self::Csv,
            _ if ends("msgpack") || detail == "vnd.msgpack" => Self::MsgPack,
            _ if detail == "event-stream" => Self::Events,
            _ => return None,
        })
    }

    fn sniff(mime: &str, body: &[u8]) -> Self {
        let body = without_mark(body);
        let head = &body[..body.len().min(1024)];
        if let Some((kind, _)) = media(head) {
            return kind;
        }
        let (charset, _) = charset::detect("", head);
        if head.contains(&0) && !charset.starts_with("UTF-16") {
            return Self::Binary;
        }
        match head.trim_ascii_start().first() {
            Some(b'{' | b'[') if is_json(body) => Self::Json,
            Some(b'<') if is_page(head) => Self::Html,
            Some(b'<') => Self::Xml,
            _ if charset != "UTF-8" => Self::Text,
            // Declared text that is not UTF-8 is text in another charset.
            _ if mime.starts_with("text/") || is_utf8(head) => Self::Text,
            _ => Self::Binary,
        }
    }

    /// There is text to read.
    pub fn is_text(self) -> bool {
        !matches!(
            self,
            Self::Image | Self::Audio | Self::Video | Self::Pdf | Self::Binary
        )
    }
}

pub(crate) fn is_json(body: &[u8]) -> bool {
    serde_json::from_slice::<IgnoredAny>(without_mark(body)).is_ok()
}

/// Drops the UTF-8 BOM many .NET servers put first.
fn without_mark(body: &[u8]) -> &[u8] {
    body.strip_prefix(b"\xef\xbb\xbf").unwrap_or(body)
}

fn is_page(body: &[u8]) -> bool {
    let head = &body[..body.len().min(1024)];
    let head = String::from_utf8_lossy(head.trim_ascii_start()).to_ascii_lowercase();
    head.starts_with("<!doctype html") || head.starts_with("<html")
}

/// Valid UTF-8, or wrong only because the cut falls mid-character.
fn is_utf8(head: &[u8]) -> bool {
    std::str::from_utf8(head).map_or_else(|error| error.error_len().is_none(), |_| true)
}

/// Recognises images, audio, video and PDF by leading bytes.
pub(crate) fn media(body: &[u8]) -> Option<(ContentKind, &'static str)> {
    use ContentKind::{Audio, Image, Pdf, Video};
    const STARTS: [(&[u8], ContentKind, &str); 12] = [
        (b"%PDF-", Pdf, "application/pdf"),
        (b"\x89PNG\r\n\x1a\n", Image, "image/png"),
        (b"\xff\xd8\xff", Image, "image/jpeg"),
        (b"GIF87a", Image, "image/gif"),
        (b"GIF89a", Image, "image/gif"),
        (b"II*\0", Image, "image/tiff"),
        (b"MM\0*", Image, "image/tiff"),
        (b"\0\0\x01\0", Image, "image/x-icon"),
        (b"ID3", Audio, "audio/mpeg"),
        (b"fLaC", Audio, "audio/flac"),
        (b"OggS", Audio, "audio/ogg"),
        (b"\x1a\x45\xdf\xa3", Video, "video/webm"),
    ];
    if let Some((_, kind, mime)) = STARTS.iter().find(|(start, ..)| body.starts_with(start)) {
        return Some((*kind, mime));
    }
    match (body.get(..4), body.get(4..8), body.get(8..12)) {
        (Some(b"RIFF"), _, Some(b"WEBP")) => Some((Image, "image/webp")),
        (Some(b"RIFF"), _, Some(b"WAVE")) => Some((Audio, "audio/wav")),
        (_, Some(b"ftyp"), Some(b"avif")) => Some((Image, "image/avif")),
        (_, Some(b"ftyp"), Some(b"heic" | b"mif1")) => Some((Image, "image/heic")),
        (_, Some(b"ftyp"), Some(b"M4A ")) => Some((Audio, "audio/mp4")),
        (_, Some(b"ftyp"), Some(_)) => Some((Video, "video/mp4")),
        _ => None,
    }
}

/// The content is an SVG image, even when declared as plain XML.
pub(crate) fn is_svg(mime: &str, text: &str) -> bool {
    let mut end = text.len().min(1024);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let head = text[..end].trim_start();
    mime == "image/svg+xml"
        || head.starts_with("<svg")
        || (head.starts_with("<?xml") || head.starts_with("<!")) && head.contains("<svg")
}

#[cfg(test)]
mod tests {
    use super::ContentKind::{self, *};

    fn guess(mime: &str, body: impl AsRef<[u8]>) -> ContentKind {
        ContentKind::guess(mime, body.as_ref())
    }

    #[test]
    fn the_declared_type_is_believed() {
        for (mime, kind) in [
            ("application/json", Json),
            ("application/problem+json", Json),
            ("application/x-ndjson", Json),
            ("text/html", Html),
            ("application/atom+xml", Xml),
            ("image/svg+xml", Xml),
            ("application/javascript", JavaScript),
            ("text/css", Css),
            ("application/yaml", Yaml),
            ("text/x-yaml", Yaml),
            ("application/graphql", GraphQl),
            ("text/csv", Csv),
            ("text/tab-separated-values", Csv),
            ("application/x-msgpack", MsgPack),
            ("text/event-stream", Events),
            ("image/png", Image),
            ("audio/mpeg", Audio),
            ("video/mp4", Video),
            ("application/pdf", Pdf),
        ] {
            assert_eq!(guess(mime, "chữ gì đó"), kind, "{mime}");
            assert_eq!(guess(mime, ""), kind, "{mime}");
        }
    }

    #[test]
    fn a_wrong_declaration_gives_way_to_the_content() {
        assert_eq!(guess("application/json", "<!doctype html><p>502"), Html);
        assert_eq!(guess("application/json", "không phải json"), Json);
        assert_eq!(guess("text/html", " {\"a\": 1}"), Json);
        assert_eq!(guess("text/html", "{{ mẫu }}"), Html);
        assert_eq!(guess("image/png", "{\"lỗi\": 404}"), Json);
        assert_eq!(guess("application/pdf", "<html>404</html>"), Html);
    }

    #[test]
    fn a_vague_declaration_is_filled_in_from_the_content() {
        for mime in ["", "application/octet-stream", "text/plain"] {
            assert_eq!(guess(mime, "[1]"), Json, "{mime}");
            assert_eq!(guess(mime, "[ghi chú]"), Text, "{mime}");
            assert_eq!(guess(mime, "<a/>"), Xml, "{mime}");
            assert_eq!(guess(mime, "  <!DOCTYPE HTML><p>"), Html, "{mime}");
            assert_eq!(guess(mime, b"\x89PNG\r\n\x1a\n\0"), Image, "{mime}");
            assert_eq!(guess(mime, b"%PDF-1.7 \0"), Pdf, "{mime}");
            assert_eq!(guess(mime, b"\0\0\0\x20ftypisom"), Video, "{mime}");
            assert_eq!(guess(mime, b"a\0\0b"), Binary, "{mime}");
            assert_eq!(guess(mime, b"\xff\xfea\0b\0"), Text, "{mime}");
            assert_eq!(guess(mime, "Tiếng Việt 🦗"), Text, "{mime}");
            assert_eq!(guess(mime, "\u{feff}{\"a\": 1}"), Json, "{mime}");
            assert_eq!(guess(mime, "\u{feff}<html>"), Html, "{mime}");
            assert_eq!(guess(mime, ""), Text, "{mime}");
        }
        assert_eq!(guess("text/plain", b"Ti\xeang"), Text);
        assert_eq!(guess("", b"Ti\xeang"), Binary);
    }
}
