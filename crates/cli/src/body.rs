//! Body của request và response ở dạng chữ để in ra.

use std::borrow::Cow;

use encoding_rs::{Encoding, UTF_8};
use s1post_core::{Body, Part};

use crate::text::size;

/// Body ở dạng chữ, theo bảng mã ghi trong `Content-Type`. `None` khi là dữ liệu nhị phân.
pub fn decode<'a>(body: &'a [u8], content_type: Option<&str>) -> Option<Cow<'a, str>> {
    let kind = content_type.unwrap_or_default();
    let charset = kind.split(';').skip(1).find_map(|param| {
        let (name, value) = param.split_once('=')?;
        let value = value.trim().trim_matches('"');
        name.trim().eq_ignore_ascii_case("charset").then_some(value)
    });
    let named = charset.and_then(|name| Encoding::for_label(name.as_bytes()));
    let (text, _, broken) = named.unwrap_or(UTF_8).decode(body);
    let is_text = !broken || kind.trim_start().to_ascii_lowercase().starts_with("text/");
    (is_text && !text.contains('\0')).then_some(text)
}

/// Body để in: chữ thì giữ nguyên, dữ liệu nhị phân thì chỉ báo kích thước.
pub fn body_text(body: &[u8], content_type: Option<&str>) -> String {
    match decode(body, content_type) {
        Some(text) => text.into_owned(),
        None => format!("(dữ liệu nhị phân, {})", size(body.len() as u64)),
    }
}

/// Body của request để in. File chỉ in tên, vì có thể rất lớn.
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
            // Tên bảng mã lạ thì đọc như UTF-8.
            ("cà".as_bytes(), "text/plain; charset=la", "cà"),
            // Server nói là chữ nhưng quên ghi bảng mã: đọc được phần nào hay phần đó.
            (b"c\xe0", "text/html", "c\u{fffd}"),
        ] {
            assert_eq!(read(body, kind).as_deref(), Some(text), "{kind}");
        }
        assert_eq!(read(b"c\xe0", "image/png"), None);
    }

    #[test]
    fn binary_data_is_only_measured() {
        assert_eq!(body_text(b"\x89PNG\0", None), "(dữ liệu nhị phân, 5 B)");
    }
}
