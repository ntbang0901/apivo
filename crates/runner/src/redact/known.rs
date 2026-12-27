//! Tìm những giá trị đã biết là bí mật, viết thẳng hay đã mã hóa.

use std::{
    borrow::Cow,
    collections::{BTreeSet, HashSet},
    ops::{Bound, Range},
};

use base64::{
    Engine,
    engine::general_purpose::{STANDARD_NO_PAD, URL_SAFE_NO_PAD},
};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde_json::Value;
use url::form_urlencoded;

use super::{
    SHORTEST,
    fields::{MASKED, Spots},
    fragments::Fragments,
};

/// Ngắn hơn thì trùng với đoạn base64 bất kỳ quá dễ.
const SHORTEST_BASE64: usize = 6;

/// Những ký tự mà encodeURIComponent của JavaScript mã hóa.
const COMPONENT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'!')
    .remove(b'~')
    .remove(b'*')
    .remove(b'\'')
    .remove(b'(')
    .remove(b')');

/// Số byte dùng để loại nhanh những vị trí chắc chắn không phải bí mật.
const HEAD: usize = 4;

/// Chỉ thêm, không bớt: token cũ vẫn dùng được sau khi script đã lấy token mới.
#[derive(Clone, Debug, Default)]
pub(super) struct Known {
    given: BTreeSet<String>,
    /// Để so với chữ y nguyên.
    exact: Set,
    /// Để so với chữ đã gỡ mã hóa. Bí mật cũng được gỡ như vậy, nên `%2f`, `%2F`, `\/` và `/` khớp
    /// nhau.
    plain: Set,
    fragments: Fragments,
}

/// Biết chắc tới đâu, để quyết định có che cả từng đoạn của bí mật không.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Trust {
    /// Người dùng nói đây là bí mật.
    Sure,
    /// Đoán theo tên của ô chứa nó.
    Guess,
    /// Cả một object JSON: tên các ô trong đó không phải bí mật.
    WholeOnly,
}

#[derive(Clone, Debug, Default)]
struct Set {
    values: BTreeSet<Vec<u8>>,
    heads: HashSet<[u8; HEAD]>,
    first: BTreeSet<u8>,
    longest: usize,
}

impl Known {
    pub fn add(&mut self, secret: &str, trust: Trust) {
        self.add_exact(secret, trust);
        // Server và nhiều hàm bỏ khoảng trắng thừa ở hai đầu.
        self.add_exact(secret.trim(), trust);
    }

    fn add_exact(&mut self, secret: &str, trust: Trust) {
        if secret.chars().count() < SHORTEST || !self.given.insert(secret.to_owned()) {
            return;
        }
        if trust != Trust::WholeOnly {
            self.fragments.add(secret, trust == Trust::Sure);
        }
        let quoted = Value::from(secret).to_string();
        self.exact.add(secret.into());
        // Hai dạng này có thể đứng sát một dấu làm việc gỡ mã hóa hiểu sai, nên so thêm y nguyên.
        self.exact.add(quoted[1..quoted.len() - 1].into());
        let percent = utf8_percent_encode(secret, NON_ALPHANUMERIC).to_string();
        self.exact.add(percent.into());
        let mut plain = vec![];
        let mut at = 0;
        while at < secret.len() {
            at = decode(secret.as_bytes(), at, &mut plain);
        }
        self.exact.add(plain.clone());
        self.plain.add(plain);
    }

    /// Nhớ thêm dạng base64, kể cả khi bí mật nằm giữa một chữ dài hơn như `tên:mật-khẩu`. Lúc đó nó
    /// rơi vào một trong ba cách xếp byte, và chỉ những ký tự do riêng nó quyết định là so được.
    pub fn add_base64(&mut self, secret: &str) {
        self.add_packed(secret);
        // Chuẩn OAuth 2 đòi mã hóa mật khẩu như một ô của form rồi mới đặt vào Basic, và script thì hay
        // dùng encodeURIComponent cho việc đó.
        let form = form_urlencoded::byte_serialize(secret.as_bytes()).collect::<String>();
        let component = utf8_percent_encode(secret, COMPONENT).to_string();
        for encoded in BTreeSet::from([form, component]) {
            if encoded != secret {
                self.add_packed(&encoded);
            }
        }
    }

    fn add_packed(&mut self, secret: &str) {
        for before in 0..3 {
            let mut bytes = vec![0; before];
            bytes.extend(secret.as_bytes());
            let from = (before * 8).div_ceil(6);
            let to = bytes.len() * 8 / 6;
            for engine in [STANDARD_NO_PAD, URL_SAFE_NO_PAD] {
                let text = engine.encode(&bytes);
                if to >= from + SHORTEST_BASE64 {
                    self.exact.add(text[from..to].into());
                }
            }
        }
    }

    pub fn is(&self, text: &str) -> bool {
        self.given.contains(text)
    }

    pub fn spots(&self, text: &str) -> Spots {
        let bytes = text.as_bytes();
        let mut spots = self.exact.find(bytes, as_is);
        if text.contains(['%', '\\', '&', '+']) {
            spots.extend(self.plain.find(bytes, decode));
            spots.sort_by_key(|range| range.start);
        }
        spots.extend(self.fragments.find(text, &spots));
        let masked = |range| (range, Cow::Borrowed(MASKED));
        spots.into_iter().map(masked).collect()
    }

    pub fn is_in(&self, bytes: &[u8]) -> bool {
        !self.exact.find(bytes, as_is).is_empty()
    }

    /// Số byte ở cuối `text` có thể là phần đầu của một giá trị đã biết mà phần sau chưa tới.
    pub fn unfinished(&self, text: &str) -> usize {
        // Một ký tự viết dạng `\u0026` dài gấp sáu.
        let longest = self.exact.longest.max(self.plain.longest.saturating_mul(6));
        let text = text.as_bytes();
        let start = (text.len().saturating_sub(longest)..text.len()).find(|at| {
            self.exact.may_start(text, *at, |_, _| false, as_is)
                || self.plain.may_start(text, *at, may_be_cut, decode)
        });
        start.map_or(0, |at| text.len() - at)
    }
}

impl Set {
    fn add(&mut self, value: Vec<u8>) {
        let Some(head) = value.first_chunk() else {
            return;
        };
        self.heads.insert(*head);
        self.first.insert(head[0]);
        self.longest = self.longest.max(value.len());
        self.values.insert(value);
    }

    /// `read` đọc một ký tự ở vị trí đã cho, có thể đang mã hóa, rồi trả về vị trí ngay sau nó.
    fn find(
        &self,
        text: &[u8],
        read: impl Fn(&[u8], usize, &mut Vec<u8>) -> usize,
    ) -> Vec<Range<usize>> {
        let mut found = vec![];
        if self.values.is_empty() {
            return found;
        }
        let mut is_first = [false; 256];
        for byte in &self.first {
            is_first[usize::from(*byte)] = true;
        }
        let mut key = vec![];
        let mut at = 0;
        while at < text.len() {
            key.clear();
            let next = read(text, at, &mut key);
            if is_first[usize::from(key[0])]
                && let Some(length) = self.match_at(text, next, &mut key, &read)
            {
                let mut end = at;
                key.clear();
                while key.len() < length {
                    end = read(text, end, &mut key);
                }
                found.push(at..end);
            }
            at = next;
        }
        found
    }

    /// Phần chữ từ `at` tới hết là phần đầu của một bí mật. `is_cut` cho biết ký tự ở vị trí đó có thể
    /// còn thiếu, nên chưa đọc được.
    fn may_start(
        &self,
        text: &[u8],
        mut at: usize,
        is_cut: impl Fn(&[u8], usize) -> bool,
        read: impl Fn(&[u8], usize, &mut Vec<u8>) -> usize,
    ) -> bool {
        if self.values.is_empty() {
            return false;
        }
        let mut key = vec![];
        while at < text.len() && !is_cut(text, at) {
            at = read(text, at, &mut key);
            let is_known = match key.first_chunk::<HEAD>() {
                Some(head) => self.heads.contains(head),
                None => self.first.contains(&key[0]),
            };
            if !is_known || key.len() >= self.longest {
                return false;
            }
        }
        let after = (Bound::Included(key.as_slice()), Bound::Unbounded);
        let mut longer = self.values.range::<[u8], _>(after);
        longer.next().is_some_and(|value| value.starts_with(&key))
    }

    /// Độ dài của bí mật dài nhất nằm ở đầu `key` cộng phần chữ từ `at`.
    fn match_at(
        &self,
        text: &[u8],
        mut at: usize,
        key: &mut Vec<u8>,
        read: impl Fn(&[u8], usize, &mut Vec<u8>) -> usize,
    ) -> Option<usize> {
        while key.len() < HEAD && at < text.len() {
            at = read(text, at, key);
        }
        if !self.heads.contains(key.first_chunk::<HEAD>()?) {
            return None;
        }
        // Nhiều token mở đầu giống nhau, nên trùng phần đầu chưa đủ để đọc dài bằng bí mật dài nhất.
        let mut checked_at = 32;
        while key.len() < self.longest && at < text.len() {
            if key.len() >= checked_at {
                let after = (Bound::Included(key.as_slice()), Bound::Unbounded);
                let mut longer = self.values.range::<[u8], _>(after);
                if !longer.next().is_some_and(|value| value.starts_with(key)) {
                    break;
                }
                checked_at *= 2;
            }
            at = read(text, at, key);
        }
        // Giá trị đứng ngay trước `key` trong danh sách đã xếp hoặc là phần đầu của `key`, hoặc cho
        // biết phần đầu chung dài tới đâu, và chỉ còn phải tìm trong phần đó.
        let mut key = key.as_slice();
        loop {
            let near = self
                .values
                .range::<[u8], _>((Bound::Unbounded, Bound::Included(key)))
                .next_back()?;
            let same = near.iter().zip(key).take_while(|(a, b)| a == b).count();
            if same == near.len() {
                return Some(same);
            }
            if same < HEAD {
                return None;
            }
            key = &key[..same];
        }
    }
}

/// Ký tự mã hóa ở `at` có thể còn thiếu phần sau, vì chữ dừng ngay trong nó. Nhận dư chỉ làm chữ ra
/// chậm hơn vài ký tự.
fn may_be_cut(text: &[u8], at: usize) -> bool {
    /// Dài nhất là một cặp `\ud83d\ude00`.
    const LONGEST: usize = 12;
    let rest = &text[at..];
    let is_part = |byte: &u8| byte.is_ascii_alphanumeric() || b"%\\&#;".contains(byte);
    matches!(rest[0], b'%' | b'\\' | b'&') && rest.len() < LONGEST && rest.iter().all(is_part)
}

fn as_is(text: &[u8], at: usize, out: &mut Vec<u8>) -> usize {
    out.push(text[at]);
    at + 1
}

/// Đọc một ký tự, gỡ các kiểu mã hóa hay gặp: phần trăm, form, JSON, HTML, kể cả khi mã hóa nhiều lần.
fn decode(text: &[u8], at: usize, out: &mut Vec<u8>) -> usize {
    let decoded = match text[at] {
        b'%' => percent(text, at + 1),
        b'\\' => backslash(text, at + 1),
        b'&' => entity(text, at + 1),
        b'+' => Some(('+', at + 1)),
        _ => None,
    };
    match decoded {
        // Form viết dấu cách thành "+", nên coi hai dấu này là một.
        Some(('+', end)) => {
            out.push(b' ');
            end
        }
        // Một byte của `%C3%A9` chưa đủ thành một chữ.
        Some((c, end)) if text[at] == b'%' => {
            out.push(c as u8);
            end
        }
        Some((c, end)) => {
            out.extend(c.encode_utf8(&mut [0; 4]).bytes());
            end
        }
        None => {
            out.push(text[at]);
            at + 1
        }
    }
}

fn hex(text: &[u8], at: usize, length: usize) -> Option<u32> {
    let digits = std::str::from_utf8(text.get(at..at + length)?).ok()?;
    let is_hex = digits.bytes().all(|digit| digit.is_ascii_hexdigit());
    u32::from_str_radix(digits, 16).ok().filter(|_| is_hex)
}

fn percent(text: &[u8], mut at: usize) -> Option<(char, usize)> {
    while text[at..].starts_with(b"25") && hex(text, at + 2, 2).is_some() {
        at += 2;
    }
    let byte = u8::try_from(hex(text, at, 2)?).ok()?;
    Some((char::from(byte), at + 2))
}

fn backslash(text: &[u8], mut at: usize) -> Option<(char, usize)> {
    while text.get(at) == Some(&b'\\') {
        at += 1;
    }
    let c = match text.get(at) {
        Some(b'n') => '\n',
        Some(b'r') => '\r',
        Some(b't') => '\t',
        Some(quote @ (b'"' | b'\'' | b'/')) => char::from(*quote),
        Some(b'u') => return Some(unicode(text, at + 1).unwrap_or(('\\', at))),
        _ => return Some(('\\', at)),
    };
    Some((c, at + 1))
}

/// Bốn chữ số sau `\u`. Chữ ngoài bảng cơ bản được viết thành hai nửa.
fn unicode(text: &[u8], at: usize) -> Option<(char, usize)> {
    let unit = hex(text, at, 4)?;
    if let Some(c) = char::from_u32(unit) {
        return Some((c, at + 4));
    }
    let low = hex(text, at + 6, 4).filter(|_| text[at + 4..].starts_with(b"\\u"))?;
    let pair = [u16::try_from(unit).ok()?, u16::try_from(low).ok()?];
    let c = char::decode_utf16(pair).next()?.ok()?;
    Some((c, at + 10))
}

fn entity(text: &[u8], mut at: usize) -> Option<(char, usize)> {
    const NAMES: [(&[u8], char); 7] = [
        (b"lt;", '<'),
        (b"gt;", '>'),
        (b"quot;", '"'),
        (b"apos;", '\''),
        (b"#39;", '\''),
        (b"#x27;", '\''),
        (b"#34;", '"'),
    ];
    let start = at;
    while text[at..].starts_with(b"amp;") {
        at += 4;
    }
    let known = NAMES.iter().find(|(name, _)| text[at..].starts_with(name));
    match known {
        Some((name, c)) => Some((*c, at + name.len())),
        None => (at > start).then_some(('&', at)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find<'a>(secrets: &[&str], text: &'a str) -> Vec<&'a str> {
        let mut known = Known::default();
        secrets
            .iter()
            .for_each(|secret| known.add(secret, Trust::Sure));
        let mut spots = known.spots(text);
        spots.sort_by_key(|(range, _)| (range.start, range.end));
        spots.dedup();
        spots.into_iter().map(|(range, _)| &text[range]).collect()
    }

    #[test]
    fn an_encoded_secret_is_still_found() {
        let secret = "a b+c/\"d\"é&😀";
        for shown in [
            "a b+c/\"d\"é&😀",
            "a%20b%2Bc%2F%22d%22%C3%A9%26%F0%9F%98%80",
            "a+b%2bc%2f%22d%22%c3%a9%26%f0%9f%98%80",
            "a%20b+c/%22d%22é&😀",
            "a%2520b%252Bc%252F%2522d%2522%25C3%25A9%2526%25F0%259F%2598%2580",
            r#"a b+c\/\"d\"\u00e9\u0026\ud83d\ude00"#,
            r#"a b+c/\\\"d\\\"é&😀"#,
            "a b+c/&quot;d&#34;é&amp;😀",
            "a b+c/&amp;quot;d&quot;é&amp;amp;😀",
        ] {
            assert_eq!(find(&[secret], &format!("<{shown}>")), [shown]);
        }
    }

    #[test]
    fn a_secret_that_looks_encoded_is_found_too() {
        for (secret, text) in [
            ("a%20b\"c", r#"{"a":"a%20b\"c"}"#),
            ("a%20b\"c", "x=a%2520b%22c"),
            (r"C:\new1", r#""C:\\new1""#),
            (r"kết1\", r#""kết1\\""#),
            ("token123", r"C:\token123"),
            ("100%", "x=100%"),
        ] {
            assert_eq!(find(&[secret], text).len(), 1, "{text}");
        }
    }

    #[test]
    fn the_longest_secret_wins() {
        let secrets = ["abcd", "abcdefgh", "abcdxyz", "abce"];
        assert_eq!(
            find(&secrets, "abcdefgh abcdefg abcdx abc abce"),
            ["abcdefgh", "abcd", "abcd", "abce"]
        );
    }

    #[test]
    fn a_secret_is_found_inside_base64() {
        for secret in ["mật-khẩu-1", "s3cr3t>>?", "abcdef"] {
            let mut known = Known::default();
            known.add_base64(secret);
            for before in ["", "a", "an", "an:", "người dùng:"] {
                for after in ["", "x", "\n"] {
                    let plain = format!("{before}{secret}{after}");
                    for engine in [STANDARD_NO_PAD, URL_SAFE_NO_PAD] {
                        let text = engine.encode(&plain);
                        assert_eq!(known.spots(&text).len(), 1, "{plain:?}");
                    }
                }
            }
            assert!(known.spots("SGVsbG8gd29ybGQ=").is_empty());
        }
    }

    #[test]
    fn a_secret_encoded_for_a_form_is_found_inside_base64() {
        let mut known = Known::default();
        known.add_base64("mật khẩu+(1)");
        for encoded in [
            "m%E1%BA%ADt+kh%E1%BA%A9u%2B%281%29",
            "m%E1%BA%ADt%20kh%E1%BA%A9u%2B(1)",
        ] {
            let text = STANDARD_NO_PAD.encode(format!("ứng dụng:{encoded}"));
            assert_eq!(known.spots(&text).len(), 1, "{encoded}");
        }
    }

    #[test]
    fn only_the_start_of_a_secret_waits_for_the_rest() {
        let mut known = Known::default();
        known.add("khóa/bí&mật-9731", Trust::Sure);
        let unfinished = |text: &str| {
            let length = known.unfinished(text);
            text[text.len() - length..].to_owned()
        };
        for (text, held) in [
            ("data: xong rồi\n\n", ""),
            ("data: 9731", ""),
            ("dùng khóa/bí&", "khóa/bí&"),
            ("dùng khóa%2Fb%C3%AD-khác", ""),
            ("dùng khóa%2Fb%C3%AD%2", "khóa%2Fb%C3%AD%2"),
            (r"dùng kh\u00f3a\/b\u00", r"kh\u00f3a\/b\u00"),
            ("dùng khóa/bí&amp", "khóa/bí&amp"),
        ] {
            assert_eq!(unfinished(text), held, "{text}");
        }
        assert_eq!(Known::default().unfinished("a%2"), 0);
    }

    #[test]
    fn near_misses_are_left_alone() {
        for text in [
            "abc", "abc%", "ab%zz", r"ab\u12", "ab&am", "%", "\\", "&", "",
        ] {
            assert!(find(&["abcd", "ab%2"], text).is_empty(), "{text}");
        }
    }
}
