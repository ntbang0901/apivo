//! Đọc và viết lại địa chỉ để tìm và để hiện.

use percent_encoding::{AsciiSet, CONTROLS, percent_decode, utf8_percent_encode};
use s1post_runner::MASK;
use s1post_store::RequestDoc;

pub(super) fn full_url(doc: &RequestDoc) -> String {
    let on = doc.params.iter().filter(|param| param.enabled);
    let query: Vec<_> = on
        .map(|param| match &param.value {
            Some(value) => format!("{}={value}", param.name),
            None => param.name.clone(),
        })
        .collect();
    if query.is_empty() {
        return doc.url.clone();
    }
    let (address, hash) = doc.url.split_at(doc.url.find('#').unwrap_or(doc.url.len()));
    format!("{address}?{}{hash}", query.join("&"))
}

pub(super) fn without_scheme(url: &str) -> &str {
    let cut = |scheme: &str| {
        let start = url.get(..scheme.len())?;
        start
            .eq_ignore_ascii_case(scheme)
            .then(|| &url[scheme.len()..])
    };
    cut("https://").or_else(|| cut("http://")).unwrap_or(url)
}

/// Địa chỉ đã gửi được mã hóa hết. Đổi `%E1%BA%BF` về lại chữ có dấu và `%20` về dấu cách để người
/// dùng đọc được; những mã khác như `%2F` thì giữ, vì bỏ đi là thành địa chỉ khác.
pub(super) fn readable(url: &str) -> String {
    let mut out = String::with_capacity(url.len());
    let mut rest = url;
    while let Some(at) = rest.find('%') {
        out += &rest[..at];
        rest = &rest[at..];
        let is_code = |code: &[u8]| code[0] == b'%' && code[1..].iter().all(u8::is_ascii_hexdigit);
        let codes = rest
            .as_bytes()
            .chunks_exact(3)
            .take_while(|code| is_code(code));
        let (codes, after) = rest.split_at((codes.count() * 3).max(1));
        rest = after;
        let decoded: Vec<u8> = percent_decode(codes.as_bytes()).collect();
        for part in decoded.utf8_chunks() {
            for c in part.valid().chars() {
                if c == ' ' || !c.is_ascii() && !c.is_control() {
                    out.push(c);
                } else if codes.len() == 1 {
                    out.push('%');
                } else {
                    out += &c.to_string().bytes().map(code).collect::<String>();
                }
            }
            out.extend(part.invalid().iter().copied().map(code));
        }
    }
    out + rest
}

fn code(byte: u8) -> String {
    format!("%{byte:02X}")
}

/// Cách viết của `text` trong một địa chỉ đã gửi.
pub(super) fn encoded(text: &str) -> String {
    const SPACE: &AsciiSet = &CONTROLS.add(b' ');
    utf8_percent_encode(text, SPACE).to_string()
}

/// Che tên và mật khẩu viết ngay trong địa chỉ. Còn nguyên `{{biến}}` thì chưa phải giá trị thật.
pub(super) fn without_login(url: &str) -> String {
    let start = url.find("://").map_or(0, |at| at + 3);
    let host = &url[start..];
    let host = &host[..host.find(['/', '?', '#']).unwrap_or(host.len())];
    match host.rfind('@') {
        Some(end) if !host[..end].contains("{{") => {
            format!("{}{MASK}{}", &url[..start], &url[start + end..])
        }
        _ => url.to_owned(),
    }
}

/// `url` có thể là `template` sau khi thay các `{{biến}}` không.
pub(super) fn fills(template: &str, url: &str) -> bool {
    let mut literals = template.split("{{").enumerate().map(|(at, part)| match at {
        0 => part,
        _ => part.split_once("}}").map_or(part, |(_, after)| after),
    });
    let first = literals.next().unwrap_or_default();
    let Some(mut rest) = url.strip_prefix(first) else {
        return false;
    };
    let mut ended = rest.is_empty();
    for literal in literals {
        let Some(at) = rest.find(literal) else {
            return false;
        };
        rest = &rest[at + literal.len()..];
        // Biến đứng cuối nhận hết phần còn lại.
        ended = rest.is_empty() || literal.is_empty();
    }
    ended
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_letters_and_spaces_are_decoded() {
        for (url, shown) in [
            (
                "https://a.vn/s%C3%A1ch?q=D%e1%ba%bf%20m%C3%A8n",
                "https://a.vn/sách?q=Dế mèn",
            ),
            ("a.vn/%F0%9F%A6%97", "a.vn/🦗"),
            ("a.vn/100%25%2Fa%2fb", "a.vn/100%25%2Fa%2Fb"),
            ("50% & %zz %", "50% & %zz %"),
            ("%C3%28%C3", "%C3%28%C3"),
            ("%E2%80", "%E2%80"),
            ("Bưởi%", "Bưởi%"),
            ("", ""),
        ] {
            assert_eq!(readable(url), shown, "{url}");
        }
    }

    #[test]
    fn a_login_in_the_address_is_hidden() {
        for (url, shown) in [
            ("https://an:mk9@a.vn/x@y", "https://****@a.vn/x@y"),
            ("an:mk@9@a.vn", "****@a.vn"),
            (
                "https://{{ten}}:{{khoa}}@a.vn",
                "https://{{ten}}:{{khoa}}@a.vn",
            ),
            ("https://a.vn?email=an@b.vn", "https://a.vn?email=an@b.vn"),
        ] {
            assert_eq!(without_login(url), shown);
        }
    }
}
