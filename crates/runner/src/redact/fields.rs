//! Tìm chỗ ghi bí mật trong URL và body, dựa vào tên của ô chứa nó.

use std::{borrow::Cow, ops::Range};

use percent_encoding::percent_decode_str;

use super::MASK;

/// So với phần cuối của tên, sau khi bỏ mọi dấu câu và đổi sang chữ thường.
const ENDINGS: [&str; 11] = [
    "password",
    "passwd",
    "passphrase",
    "secret",
    "token",
    "apikey",
    "authkey",
    "secretkey",
    "privatekey",
    "matkhau",
    "mậtkhẩu",
];

/// Cũng kết thúc bằng "token" nhưng chỉ dùng để lấy trang tiếp theo.
const HARMLESS: [&str; 4] = ["pagetoken", "nexttoken", "continuationtoken", "synctoken"];

const SIGNATURES: [&str; 4] = ["sig", "signature", "xamzsignature", "xgoogsignature"];

const FORM_PART: &str = "Content-Disposition: form-data;";

/// Những đoạn phải thay, theo thứ tự trong chữ, kèm chữ thay vào.
type Spots = Vec<(Range<usize>, &'static str)>;

fn plain(name: &str) -> String {
    let letters = name.chars().filter(|c| c.is_alphanumeric());
    letters.flat_map(char::to_lowercase).collect()
}

/// Tên có nghe như ô chứa bí mật không, ví dụ `access_token`, `user[password]`.
pub(super) fn names_secret(name: &str) -> bool {
    let name = plain(name);
    let ends_with = |endings: &[&str]| endings.iter().any(|end| name.ends_with(end));
    matches!(name.as_str(), "pwd" | "authorization") || ends_with(&ENDINGS) && !ends_with(&HARMLESS)
}

/// Như trên, thêm chữ ký trong URL: có URL đó là vào được, không cần đăng nhập.
pub(super) fn opens_a_url(name: &str) -> bool {
    names_secret(name) || SIGNATURES.contains(&plain(name).as_str())
}

/// Ô trống thì không có gì để che. Còn nguyên {{biến}} thì chưa phải giá trị thật, và người dùng cần
/// thấy nó.
pub(super) fn worth_hiding(value: &str) -> bool {
    let value = percent_decode_str(value).decode_utf8_lossy();
    let is_template = value.contains("{{") && value.ends_with("}}");
    !value.is_empty() && !is_template
}

pub(super) fn replace(text: Cow<'_, str>, spots: Spots) -> String {
    let mut text = text.into_owned();
    // Thay từ cuối lên để các vị trí phía trước không bị lệch.
    for (range, shown) in spots.into_iter().rev() {
        text.replace_range(range, shown);
    }
    text
}

/// Tham số nằm sau dấu "?", và sau cả dấu "#", nơi OAuth hay trả token về.
pub(super) fn in_url(url: &str) -> Spots {
    let mut spots = vec![];
    let mut at = 0;
    for (index, part) in url.split(['?', '#']).enumerate() {
        if index > 0 {
            let found = in_pairs(part).into_iter();
            spots.extend(found.map(|(range, shown)| (range.start + at..range.end + at, shown)));
        }
        at += part.len() + 1;
    }
    spots
}

/// Các cặp `tên=giá trị` nối bằng "&".
pub(super) fn in_pairs(text: &str) -> Spots {
    let mut spots = vec![];
    let mut at = 0;
    for pair in text.split('&') {
        if let Some((name, value)) = pair.split_once('=') {
            let decoded = percent_decode_str(name).decode_utf8_lossy();
            if opens_a_url(&decoded) && worth_hiding(value) {
                let end = at + pair.len();
                spots.push((end - value.len()..end, MASK));
            }
        }
        at += pair.len() + 1;
    }
    spots
}

/// Các ô `"tên": "giá trị"`, kể cả khi chữ bị cắt cụt hoặc chỉ có một đoạn là JSON.
pub(super) fn in_json(text: &str) -> Spots {
    let mut spots = vec![];
    let mut at = 0;
    while let Some(found) = text[at..].find('"') {
        let start = at + found;
        at = string_end(text, start);
        let name = text[start..at].trim_matches('"');
        let Some(value) = after_colon(text, at).filter(|_| names_secret(name)) else {
            continue;
        };
        let end = match text.as_bytes().get(value) {
            Some(b'"') => string_end(text, value),
            Some(b'-' | b'0'..=b'9') => {
                let rest = &text[value..];
                let other = |c: char| !c.is_ascii_alphanumeric() && !matches!(c, '.' | '+' | '-');
                value + rest.find(other).unwrap_or(rest.len())
            }
            _ => continue,
        };
        if worth_hiding(text[value..end].trim_matches('"')) {
            spots.push((value..end, "\"****\""));
        }
        at = end;
    }
    spots
}

/// Vị trí ngay sau dấu nháy đóng. Không có dấu nháy đóng thì là cuối chữ.
fn string_end(text: &str, start: usize) -> usize {
    let bytes = text.as_bytes();
    let mut at = start + 1;
    while let Some(byte) = bytes.get(at) {
        match byte {
            b'\\' => at += 2,
            b'"' => return at + 1,
            _ => at += 1,
        }
    }
    text.len()
}

fn after_colon(text: &str, at: usize) -> Option<usize> {
    let rest = text[at..].trim_start().strip_prefix(':')?;
    Some(text.len() - rest.trim_start().len())
}

/// Các ô chữ của `multipart/form-data`.
pub(super) fn in_multipart(text: &str) -> Spots {
    let mut spots = vec![];
    let mut at = 0;
    while let Some(found) = text[at..].find(FORM_PART) {
        let start = at + found;
        let Some(head) = text[start..].find("\r\n\r\n") else {
            break;
        };
        let value = start + head + 4;
        at = text[value..]
            .find("\r\n--")
            .map_or(text.len(), |len| value + len);
        let head = &text[start..value];
        let name = head
            .split("name=\"")
            .nth(1)
            .and_then(|rest| rest.split('"').next());
        let hides = name.is_some_and(names_secret) && !head.contains("filename=");
        if hides && worth_hiding(&text[value..at]) {
            spots.push((value..at, MASK));
        }
    }
    spots
}

pub(super) fn is_multipart(text: &str) -> bool {
    text.contains(FORM_PART)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_tells_whether_the_field_is_secret() {
        for name in [
            "password",
            "user[password]",
            "client_secret",
            "accessToken",
            "X-Api-Key",
            "pwd",
            "mật khẩu",
            "mat_khau",
            "Authorization",
        ] {
            assert!(names_secret(name), "{name}");
        }
        for name in [
            "token_type",
            "tokenUrl",
            "secretName",
            "nextPageToken",
            "continuation_token",
            "key",
            "passenger",
            "user",
            "",
        ] {
            assert!(!names_secret(name), "{name}");
        }
        for name in ["sig", "Signature", "X-Amz-Signature"] {
            assert!(opens_a_url(name) && !names_secret(name), "{name}");
        }
    }
}
