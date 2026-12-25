use s1post_core::WireUrl;

const HEX: &[u8; 16] = b"0123456789ABCDEF";

fn escape(byte: u8, out: &mut String) {
    out.push('%');
    out.push(HEX[usize::from(byte >> 4)].into());
    out.push(HEX[usize::from(byte & 15)].into());
}

/// Mã hóa theo RFC 3986: chỉ chữ, số và `-._~` được giữ nguyên.
pub fn strict(bytes: impl AsRef<[u8]>) -> String {
    let mut out = String::new();
    for &byte in bytes.as_ref() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(byte.into());
        } else {
            escape(byte, &mut out);
        }
    }
    out
}

/// Mã hóa một khóa hoặc giá trị query người dùng gõ. `%41` được giữ vì là đã mã hóa sẵn.
fn typed(text: &str, is_key: bool) -> String {
    let bytes = text.as_bytes();
    let mut out = String::new();
    for (at, &byte) in bytes.iter().enumerate() {
        let encoded_already = byte == b'%'
            && bytes.get(at + 1).is_some_and(u8::is_ascii_hexdigit)
            && bytes.get(at + 2).is_some_and(u8::is_ascii_hexdigit);
        let safe = byte.is_ascii_alphanumeric() || b"$+,-./:;?@[]_~".contains(&byte);
        if safe || encoded_already || (byte == b'=' && !is_key) {
            out.push(byte.into());
        } else {
            escape(byte, &mut out);
        }
    }
    out
}

/// Giải mã `%XX`. Dấu `%` không kèm hai chữ số hex được giữ nguyên.
pub fn decode(text: &str, plus_is_space: bool) -> Vec<u8> {
    let bytes = text.as_bytes();
    let digit = |at: usize| bytes.get(at).and_then(|b| (*b as char).to_digit(16));
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        match (bytes[at], digit(at + 1), digit(at + 2)) {
            (b'%', Some(high), Some(low)) => {
                out.push((high * 16 + low) as u8);
                at += 3;
                continue;
            }
            (b'+', ..) if plus_is_space => out.push(b' '),
            (byte, ..) => out.push(byte),
        }
        at += 1;
    }
    out
}

/// Tách query hoặc body urlencoded thành từng cặp còn nguyên dạng mã hóa, bỏ đoạn rỗng.
pub fn segments(query: &str) -> impl Iterator<Item = (&str, Option<&str>)> {
    query
        .split('&')
        .filter(|segment| !segment.is_empty())
        .map(|segment| match segment.split_once('=') {
            Some((key, value)) => (key, Some(value)),
            None => (segment, None),
        })
}

/// Nối thêm vào cuối query. URL kết thúc bằng `?` cho ra `?&k=v`, giống Postman.
pub fn append(url: &mut WireUrl, pair: &str) {
    url.query = Some(match url.query.take() {
        Some(query) => format!("{query}&{pair}"),
        None => pair.to_string(),
    });
}

/// Xóa mọi tham số có tên thỏa điều kiện. Không còn tham số nào thì bỏ luôn dấu `?`.
pub fn remove(url: &mut WireUrl, unwanted: impl Fn(&[u8]) -> bool) {
    let Some(query) = &url.query else { return };
    let matches = |segment: &&str| {
        let key = segment.split_once('=').map_or(*segment, |(key, _)| key);
        !segment.is_empty() && unwanted(&decode(key, false))
    };
    if !query.split('&').any(|segment| matches(&segment)) {
        return;
    }
    let kept: Vec<&str> = query
        .split('&')
        .filter(|segment| !matches(segment))
        .collect();
    url.query = (!kept.is_empty()).then(|| kept.join("&"));
}

/// Thay mọi tham số trùng tên bằng một tham số ở cuối. Không có giá trị thì chỉ ghi khóa.
pub fn replace(url: &mut WireUrl, key: &str, value: Option<&str>) {
    remove(url, |name| name == key.as_bytes());
    let key = typed(key, true);
    match value {
        Some(value) => append(url, &format!("{key}={}", typed(value, false))),
        None => append(url, &key),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_keeps_broken_escapes_and_raw_bytes() {
        assert_eq!(decode("a%2Bb+c", true), b"a+b c");
        assert_eq!(decode("a+%zz%4%FF%", false), b"a+%zz%4\xFF%");
    }
}
