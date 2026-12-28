use s1post_core::WireUrl;

const HEX: &[u8; 16] = b"0123456789ABCDEF";

fn escape(byte: u8, out: &mut String) {
    out.push('%');
    out.push(HEX[usize::from(byte >> 4)].into());
    out.push(HEX[usize::from(byte & 15)].into());
}

/// RFC 3986 encoding: only letters, digits and `-._~` are kept.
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

/// Encodes a query key or value the user typed, by the same rules as a query typed in the URL. `%` is left
/// alone because there is no telling whether the user already encoded it.
fn typed(text: &str, is_key: bool) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        let special = b"\"#&'<>".contains(&byte) || (is_key && byte == b'=');
        if special || !byte.is_ascii_graphic() {
            escape(byte, &mut out);
        } else {
            out.push(byte.into());
        }
    }
    out
}

/// Decodes `%XX`. A `%` without two hex digits is kept.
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

/// Splits a query or urlencoded body into pairs still encoded, skipping empty pieces.
pub fn segments(query: &str) -> impl Iterator<Item = (&str, Option<&str>)> {
    query
        .split('&')
        .filter(|segment| !segment.is_empty())
        .map(|segment| match segment.split_once('=') {
            Some((key, value)) => (key, Some(value)),
            None => (segment, None),
        })
}

/// Appends to the end of the query. A URL ending with `?` gives `?&k=v`.
pub fn append(url: &mut WireUrl, pair: &str) {
    url.query = Some(match url.query.take() {
        Some(query) => format!("{query}&{pair}"),
        None => pair.to_string(),
    });
}

/// Removes every parameter whose name matches. With none left, the `?` goes too.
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

/// Replaces every parameter of the same name with one at the end. Without a value only the key is written.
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
