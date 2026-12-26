//! Tìm chỗ ghi bí mật trong chữ dựa vào tên của ô chứa nó.
//!
//! Chữ có thể là body, URL, dòng console, câu lỗi, hay lẫn lộn các thứ đó, nên mọi cách đọc đều được
//! thử trên cùng một đoạn.

use std::{borrow::Cow, collections::HashMap, ops::Range};

use percent_encoding::percent_decode_str;

use super::names;

pub(super) const MASKED: &str = "****";

/// Tên dài hơn thế này thì không phải tên của một ô.
const LONGEST_NAME: usize = 100;

const MOST_NAMES: usize = 1000;

const SCHEMES: [&str; 11] = [
    "Basic",
    "Bearer",
    "Digest",
    "NTLM",
    "Negotiate",
    "Hawk",
    "OAuth",
    "Token",
    "ApiKey",
    "AWS4-HMAC-SHA256",
    "EG1-HMAC-SHA256",
];

const FORM_PART: &str = "Content-Disposition: form-data;";

/// Những đoạn phải thay, kèm chữ thay vào.
pub(super) type Spots = Vec<(Range<usize>, Cow<'static, str>)>;

type IsSecret<'a> = &'a dyn Fn(&str) -> bool;

/// Ô trống thì không có gì để che. Còn nguyên {{biến}} thì chưa phải giá trị thật, và người dùng cần
/// thấy nó.
pub(super) fn worth_hiding(value: &str) -> bool {
    let value = percent_decode_str(value.trim()).decode_utf8_lossy();
    let is_template = value.contains("{{") && value.ends_with("}}");
    let is_nothing = matches!(&*value, "" | "null" | "undefined" | "true" | "false");
    !is_nothing && !is_template
}

/// Chữ và số xen nhau đủ dài thì không phải từ thông thường.
pub(super) fn looks_random(value: &str) -> bool {
    let has = |kind: fn(&char) -> bool| value.chars().any(|c| kind(&c));
    value.chars().count() >= 8 && has(char::is_ascii_digit) && has(|c| c.is_alphabetic())
}

/// Khóa của GitHub, GitLab, Stripe, Slack luôn mở đầu như thế này, nên nhận ra được dù ô tên gì.
pub(super) fn has_key_prefix(value: &str) -> bool {
    const PREFIXES: [&str; 14] = [
        "ghp_",
        "gho_",
        "ghu_",
        "ghs_",
        "ghr_",
        "github_pat_",
        "glpat-",
        "sk_live_",
        "sk_test_",
        "rk_live_",
        "whsec_",
        "xoxb-",
        "xoxp-",
        "xapp-",
    ];
    value.len() >= 16 && PREFIXES.iter().any(|prefix| value.starts_with(prefix))
}

/// Trông như một khóa chứ không phải một từ, một con số có đơn vị hay một địa chỉ.
pub(super) fn looks_like_key(value: &str) -> bool {
    let is_address = value.contains("://");
    has_key_prefix(value) || looks_random(value) && !is_address && jumps(value) >= 3
}

/// Số lần chữ chuyển sang số, số sang chữ, chữ thường sang chữ hoa. Chuỗi ngẫu nhiên thì cứ hai ba ký tự
/// lại đổi một lần.
pub(super) fn jumps(text: &str) -> usize {
    let next = text.chars().skip(1);
    let changes = |(a, b): &(char, char)| {
        a.is_alphabetic() && b.is_ascii_digit()
            || a.is_ascii_digit() && b.is_alphabetic()
            || a.is_lowercase() && b.is_uppercase()
    };
    text.chars().zip(next).filter(changes).count()
}

/// Phần đầu nên giữ lại, như "Bearer ", để còn biết đang dùng kiểu nào.
pub(super) fn scheme_length(value: &str) -> usize {
    let word = value.split(' ').next().unwrap_or_default();
    let is_known = SCHEMES.iter().any(|known| known.eq_ignore_ascii_case(word));
    if is_known && word.len() < value.len() {
        word.len() + 1
    } else {
        0
    }
}

pub(super) fn replace<'a>(text: &'a str, mut spots: Spots) -> Cow<'a, str> {
    if spots.is_empty() {
        return Cow::Borrowed(text);
    }
    spots.sort_by_key(|(range, _)| (range.start, std::cmp::Reverse(range.end)));
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    for (range, shown) in spots {
        // Hai cách đọc cùng thấy một chỗ thì chỉ thay một lần, và bỏ phần nào có ít nhất một bên che.
        if range.start >= done {
            out.push_str(&text[done..range.start]);
            out.push_str(&shown);
        }
        done = done.max(range.end);
    }
    out.push_str(&text[done..]);
    Cow::Owned(out)
}

/// Mọi chỗ nhận ra được trong chữ bất kỳ: `"tên": "giá trị"`, `tên=giá trị`, `Tên: giá trị`, thẻ XML,
/// `{"key": tên, "value": giá trị}`, mật khẩu trong URL, JWT. JSON nằm trong chuỗi cũng đọc được.
pub(super) fn in_text(text: &str, is_secret: IsSecret) -> Spots {
    let mut scan = Scan {
        text,
        is_secret,
        judged: HashMap::new(),
        spots: vec![],
        entry: Entry::Empty,
    };
    let mut at = 0;
    while let Some(byte) = text.as_bytes().get(at) {
        let end = match byte {
            b'{' | b'}' => {
                scan.entry = Entry::Empty;
                None
            }
            b'<' => {
                scan.entry = Entry::Empty;
                scan.tag(at)
            }
            b':' if text[at..].starts_with("://") => scan.login_in_url(at + 3),
            b':' | b'=' => scan.pair(at),
            b' ' => scan.scheme(at),
            b'e' if text[at..].starts_with("eyJ") => scan.jwt(at),
            _ => None,
        };
        at = end.unwrap_or(at).max(at + 1);
    }
    scan.spots
}

struct Scan<'a> {
    text: &'a str,
    is_secret: IsSecret<'a>,
    /// Body lớn lặp lại vài tên hàng vạn lần, mà tách một tên ra từng từ thì chậm.
    judged: HashMap<&'a str, bool>,
    spots: Spots,
    entry: Entry,
}

/// Đang đọc dở một object kiểu `{"key": …, "value": …}`.
enum Entry {
    Empty,
    /// Đã gặp tên, và tên đó là bí mật.
    Secret,
    /// Gặp giá trị trước, chưa biết tên.
    Value(Range<usize>),
}

/// Các hàm đọc trả về vị trí để đọc tiếp, `None` là đọc tiếp từ ký tự sau.
impl<'a> Scan<'a> {
    fn is_secret_name(&mut self, name: &'a str, decoded: &str) -> bool {
        if let Some(known) = self.judged.get(name) {
            return *known;
        }
        let found = (self.is_secret)(decoded);
        // Có body mà mỗi tên là một mã khác nhau.
        if self.judged.len() < MOST_NAMES {
            self.judged.insert(name, found);
        }
        found
    }

    fn hide(&mut self, range: Range<usize>) {
        let value = &self.text[range.clone()];
        let start = range.start + scheme_length(value);
        if worth_hiding(&self.text[start..range.end]) {
            self.spots.push((start..range.end, MASKED.into()));
        }
    }

    fn pair(&mut self, at: usize) -> Option<usize> {
        let bytes = self.text.as_bytes();
        let next = bytes.get(at + 1).copied();
        let is_equals = bytes[at] == b'=';
        if is_equals && (next == Some(b'=') || at > 0 && b"=!<>".contains(&bytes[at - 1])) {
            return None;
        }
        let after = at + 1 + usize::from(is_equals && next == Some(b'>'));
        let name = name_before(self.text, at)?;
        let decoded = percent_decode_str(name.text).decode_utf8_lossy();
        let mut hides = self.is_secret_name(name.text, &decoded);
        let is_value = decoded.eq_ignore_ascii_case("value");
        hides |= is_value && matches!(self.entry, Entry::Secret);
        let start = after + self.text[after..].len() - self.text[after..].trim_start().len();
        if let Some(value) = quoted(self.text, start) {
            if is_value && !hides {
                self.entry = Entry::Value(value);
                return None;
            }
            if ["key", "name"]
                .iter()
                .any(|key| decoded.eq_ignore_ascii_case(key))
            {
                let names_secret = (self.is_secret)(&self.text[value.clone()]);
                match std::mem::replace(&mut self.entry, Entry::Empty) {
                    Entry::Value(range) if names_secret => self.hide(range),
                    _ if names_secret => self.entry = Entry::Secret,
                    _ => {}
                }
            }
            if !hides {
                return None;
            }
            let end = value.end;
            self.hide(value);
            return Some(end);
        }
        if !hides || self.text[start..].starts_with("{{") {
            return None;
        }
        match bytes.get(start)? {
            b'[' | b'{' => Some(self.everything_in(start)),
            b'-' | b'0'..=b'9' if name.quote.is_some() => {
                let end = number_end(self.text, start);
                self.hide_number(start..end, name.slashes);
                Some(end)
            }
            _ if name.quote.is_some() || self.text[after..start].contains('\n') => None,
            _ => self.bare(&name, &decoded, start, is_equals),
        }
    }

    /// Giá trị không có dấu nháy.
    fn bare(&mut self, name: &Name, decoded: &str, start: usize, is_equals: bool) -> Option<usize> {
        let before = self.text[..name.start].chars().next_back();
        let is_param = is_equals && before.is_none_or(|c| "?&#".contains(c));
        let last = decoded.to_lowercase();
        let is_login_header = ["authorization", "cookie"]
            .iter()
            .any(|end| last.ends_with(end));
        let stops = |c: char| match c {
            '\n' | '\r' | '"' | '\\' | '<' | '>' | '`' => true,
            _ if !is_equals && is_login_header => false,
            '&' => true,
            '#' => is_param,
            '\'' | ',' | ';' | ')' | ']' | '}' => !is_param,
            c => c.is_whitespace(),
        };
        let rest = &self.text[start..];
        let end = start + rest.find(stops).unwrap_or(rest.len());
        let value = &self.text[start..end];
        // "Mật khẩu: không đúng" là một câu, không phải một ô.
        let is_prose = !is_equals
            && !is_login_header
            && (value.chars().count() < 4 || !value.contains(|c: char| c.is_ascii_digit()));
        if is_prose {
            return None;
        }
        self.hide(start..end);
        Some(end)
    }

    fn hide_number(&mut self, range: Range<usize>, slashes: usize) {
        let quote = "\\".repeat(slashes) + "\"";
        self.spots
            .push((range, format!("{quote}{MASKED}{quote}").into()));
    }

    /// Mọi chuỗi và số trong một mảng hay object.
    fn everything_in(&mut self, start: usize) -> usize {
        let bytes = self.text.as_bytes();
        let mut depth = 0;
        let mut at = start;
        while let Some(byte) = bytes.get(at) {
            match byte {
                b'[' | b'{' => depth += 1,
                b']' | b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return at + 1;
                    }
                }
                b'"' | b'\'' | b'`' | b'\\' => {
                    if let Some(value) = quoted(self.text, at) {
                        at = value.end;
                        let slashes = self.text[..value.start - 1].len()
                            - self.text[..value.start - 1].trim_end_matches('\\').len();
                        let close = (at + slashes + 1).min(bytes.len());
                        let rest = self.text.get(close..).unwrap_or_default();
                        if !rest.trim_start().starts_with(':') {
                            self.hide(value);
                        }
                        at = close;
                        continue;
                    }
                }
                b'0'..=b'9' if !is_word(bytes[at - 1]) => {
                    let end = number_end(self.text, at);
                    if end - at >= 4 {
                        self.hide_number(at..end, 0);
                    }
                    at = end;
                    continue;
                }
                _ => {}
            }
            at += 1;
        }
        bytes.len()
    }

    /// `user:mật khẩu@` trong URL. Chỉ có tên mà trông như token thì cũng che.
    fn login_in_url(&mut self, start: usize) -> Option<usize> {
        let rest = &self.text[start..];
        let ends = |c: char| c.is_whitespace() || "/?#\"'<>\\`".contains(c);
        let authority = &rest[..rest.find(ends).unwrap_or(rest.len())];
        let (login, _) = authority.rsplit_once('@')?;
        let end = start + login.len();
        match login.split_once(':') {
            Some((user, _)) => self.hide(start + user.len() + 1..end),
            None if looks_random(login) => self.hide(start..end),
            None => {}
        }
        Some(end)
    }

    /// `<password>…</password>`
    fn tag(&mut self, at: usize) -> Option<usize> {
        let rest = &self.text[at + 1..];
        let ends = |c: char| !c.is_alphanumeric() && !"_-.:".contains(c);
        let name = &rest[..rest.find(ends)?];
        if name.is_empty() || !(self.is_secret)(name) {
            return None;
        }
        let open = rest
            .find(['<', '>'])
            .filter(|end| rest[*end..].starts_with('>'))?;
        let content = &rest[open + 1..];
        let (skipped, close) = match content.strip_prefix("<![CDATA[") {
            Some(_) => (9, "]]>"),
            None => (0, "<"),
        };
        let content = &content[skipped..];
        let start = at + 1 + open + 1 + skipped;
        let end = start + content.find(close).unwrap_or(content.len());
        if !rest[..open].ends_with('/') {
            self.hide(start..end);
        }
        Some(end)
    }

    /// `Bearer abc123` đứng một mình.
    fn scheme(&mut self, at: usize) -> Option<usize> {
        let follows = ["Bearer", "Basic", "Token"].iter().any(|word| {
            let from = at.checked_sub(word.len());
            from.and_then(|from| self.text.get(from..at))
                .is_some_and(|before| before.eq_ignore_ascii_case(word))
        });
        if !follows {
            return None;
        }
        let rest = &self.text[at + 1..];
        let ends = |c: char| !c.is_ascii_alphanumeric() && !"._~+/=-".contains(c);
        let value = &rest[..rest.find(ends).unwrap_or(rest.len())];
        if !looks_random(value) {
            return None;
        }
        self.hide(at + 1..at + 1 + value.len());
        Some(at + 1 + value.len())
    }

    fn jwt(&mut self, at: usize) -> Option<usize> {
        if at > 0 && is_word(self.text.as_bytes()[at - 1]) {
            return None;
        }
        let rest = &self.text[at..];
        let ends = |c: char| !c.is_ascii_alphanumeric() && !"._-".contains(c);
        let value = rest[..rest.find(ends).unwrap_or(rest.len())].trim_end_matches('.');
        let end = at + value.len();
        if value.len() >= 20 && value.matches('.').count() >= 2 {
            self.hide(at..end);
        }
        Some(end)
    }
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

struct Name<'a> {
    text: &'a str,
    start: usize,
    quote: Option<char>,
    /// Số dấu gạch chéo trước dấu nháy, lớn hơn 0 khi JSON nằm trong một chuỗi JSON khác.
    slashes: usize,
}

fn name_before(text: &str, at: usize) -> Option<Name<'_>> {
    let head = text[..at].trim_end_matches([' ', '\t']);
    let quote = head.chars().next_back().filter(|c| "\"'".contains(*c));
    let Some(quote) = quote else {
        let is_name = |c: char| c.is_alphanumeric() || "_-.%[]$".contains(c);
        let chars = head.char_indices().rev().take(LONGEST_NAME);
        let start = chars.take_while(|(_, c)| is_name(*c)).last()?.0;
        return Some(Name {
            text: &head[start..],
            start,
            quote: None,
            slashes: 0,
        });
    };
    let inner = &head[..head.len() - 1];
    let name = inner.trim_end_matches('\\');
    let mut chars = name.char_indices().rev().take(LONGEST_NAME);
    let start = chars.find(|(_, c)| *c == quote)?.0 + 1;
    Some(Name {
        text: &name[start..],
        start,
        quote: Some(quote),
        slashes: inner.len() - name.len(),
    })
}

/// Phần trong dấu nháy, khi có dấu nháy mở ở vị trí này. Không có dấu nháy đóng thì tới hết chữ.
fn quoted(text: &str, start: usize) -> Option<Range<usize>> {
    let bytes = text.as_bytes();
    let slashes = bytes[start..].iter().take_while(|b| **b == b'\\').count();
    let quote = *bytes.get(start + slashes)?;
    if !matches!(quote, b'"' | b'\'' | b'`') {
        return None;
    }
    let open = start + slashes + 1;
    let mut before = 0;
    for (index, byte) in bytes[open..].iter().enumerate() {
        match *byte {
            b'\\' => before += 1,
            // Mỗi lần lồng nhau, một dấu gạch chéo trong nội dung thành hai lần số dấu đang có.
            _ if *byte == quote
                && (before <= slashes || (before - slashes) % (2 * (slashes + 1)) == 0) =>
            {
                return Some(open..open + index - before.min(slashes));
            }
            _ => before = 0,
        }
    }
    Some(open..text.len())
}

fn number_end(text: &str, start: usize) -> usize {
    let rest = &text[start..];
    let ends = |c: char| !c.is_ascii_alphanumeric() && !matches!(c, '.' | '+' | '-');
    start + rest.find(ends).unwrap_or(rest.len())
}

/// Tham số nằm sau dấu "?", và sau cả dấu "#", nơi OAuth hay trả token về.
pub(super) fn in_url(url: &str, is_secret: IsSecret) -> Spots {
    let mut spots = vec![];
    let mut at = 0;
    for (index, part) in url.split(['?', '#']).enumerate() {
        if index > 0 {
            in_pairs(part, at, is_secret, &mut spots);
        }
        at += part.len() + 1;
    }
    spots
}

/// Body của form. Giá trị viết thô có thể có dấu cách, dấu phẩy.
pub(super) fn in_form(text: &str, is_secret: IsSecret) -> Spots {
    let mut spots = vec![];
    let form = text.trim();
    let first = form.split_once('=').map(|(name, _)| name);
    let is_name = |name: &str| !name.contains(|c: char| c.is_whitespace() || "\"{<:".contains(c));
    if first.is_some_and(is_name) && !form.contains('\n') {
        let start = text.len() - text.trim_start().len();
        in_pairs(form, start, is_secret, &mut spots);
    }
    spots
}

/// Các cặp `tên=giá trị` nối bằng "&", bắt đầu từ vị trí `at`.
fn in_pairs(text: &str, mut at: usize, is_secret: IsSecret, spots: &mut Spots) {
    for pair in text.split('&') {
        if let Some((name, value)) = pair.split_once('=') {
            let name = name.replace('+', " ");
            let decoded = percent_decode_str(&name).decode_utf8_lossy();
            let is_hidden = is_secret(&decoded)
                || names::is_vague(&decoded)
                    && looks_like_key(&percent_decode_str(value).decode_utf8_lossy());
            if is_hidden && worth_hiding(value) {
                let end = at + pair.len();
                spots.push((end - value.len()..end, MASKED.into()));
            }
        }
        at += pair.len() + 1;
    }
}

/// Các ô chữ của `multipart/form-data`.
pub(super) fn in_multipart(text: &str, is_secret: IsSecret) -> Spots {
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
        let hides = name.is_some_and(is_secret) && !head.contains("filename=");
        if hides && worth_hiding(&text[value..at]) {
            spots.push((value..at, MASKED.into()));
        }
    }
    spots
}
