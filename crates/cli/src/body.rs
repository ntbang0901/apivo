//! Request and response bodies as printable text.

use std::borrow::Cow;

use encoding_rs::{Encoding, UTF_8};
use s1post_core::{Body, Part, charset};

use crate::text::size;

/// The body as text, in the charset named by `Content-Type`. `None` for binary data.
pub fn decode<'a>(body: &'a [u8], content_type: Option<&str>) -> Option<Cow<'a, str>> {
    let kind = content_type.unwrap_or_default();
    let named = charset(kind).and_then(|name| Encoding::for_label(name.as_bytes()));
    let (text, _, broken) = named.unwrap_or(UTF_8).decode(body);
    let is_text = !broken || kind.trim_start().to_ascii_lowercase().starts_with("text/");
    (is_text && !text.contains('\0')).then_some(text)
}

/// The body to print: text as is, binary data only as its size.
pub fn body_text(body: &[u8], content_type: Option<&str>) -> String {
    match decode(body, content_type) {
        Some(text) => text.into_owned(),
        None => format!("(binary data, {})", size(body.len() as u64)),
    }
}

/// The request body to print. A file is only named, since it can be very large.
pub fn sent_text(body: &Body) -> String {
    let part = |part: &Part| match part {
        Part::Bytes(bytes) => body_text(bytes, None),
        Part::File { path, len } => format!("(file {}, {})", path.display(), size(*len)),
    };
    body.parts().iter().map(part).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_told_from_binary_data() {
        let read = |body: &[u8], kind: &str| decode(body, Some(kind)).map(Cow::into_owned);
        assert_eq!(decode("cà".as_bytes(), None).unwrap(), "cà");
        assert_eq!(decode(b"\x89PNG\r\n", None), None);
        assert_eq!(decode(b"a\0b", None), None);
        for (body, kind, text) in [
            (&b"c\xe0"[..], "text/plain; charset=ISO-8859-1", "cà"),
            (b"c\xe0", "text/plain;Charset=\"windows-1258\"", "cà"),
            (b"\xff\xfec\0\xe0\0", "text/plain", "cà"),
            (b"\xef\xbb\xbfc", "application/json", "c"),
            // An unknown charset name is read as UTF-8.
            ("cà".as_bytes(), "text/plain; charset=la", "cà"),
            // The server says text but names no charset: show whatever can be read.
            (b"c\xe0", "text/html", "c\u{fffd}"),
        ] {
            assert_eq!(read(body, kind).as_deref(), Some(text), "{kind}");
        }
        assert_eq!(read(b"c\xe0", "image/png"), None);
    }

    #[test]
    fn binary_data_is_only_measured() {
        assert_eq!(body_text(b"\x89PNG\0", None), "(binary data, 5 B)");
    }
}
