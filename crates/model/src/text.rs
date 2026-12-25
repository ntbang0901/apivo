use crate::ModelError;

/// Đọc byte của file thành chữ. Nhận UTF-8 và UTF-16, có hoặc không có BOM.
pub(crate) fn decode(bytes: &[u8]) -> Result<String, ModelError> {
    let utf16 = |bytes: &[u8], unit: fn([u8; 2]) -> u16| {
        let (pairs, rest) = bytes.as_chunks::<2>();
        let units = pairs.iter().map(|pair| unit(*pair));
        let text: Result<String, _> = char::decode_utf16(units).collect();
        text.ok().filter(|_| rest.is_empty())
    };
    let text = match bytes {
        [0xff, 0xfe, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xfe, 0xff, rest @ ..] => utf16(rest, u16::from_be_bytes),
        [0xef, 0xbb, 0xbf, rest @ ..] => std::str::from_utf8(rest).ok().map(str::to_owned),
        // Không có BOM: ký tự đầu của JSON và CSV luôn là ASCII nên byte 0 đứng cạnh nó.
        [first, 0, ..] if *first != 0 => utf16(bytes, u16::from_le_bytes),
        [0, second, ..] if *second != 0 => utf16(bytes, u16::from_be_bytes),
        _ => std::str::from_utf8(bytes).ok().map(str::to_owned),
    };
    text.ok_or_else(|| ModelError::Shape("file không phải chữ UTF-8 hay UTF-16".into()))
}

/// Khoảng trắng theo cách hiểu của JavaScript, tính cả BOM.
pub(crate) fn is_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}
