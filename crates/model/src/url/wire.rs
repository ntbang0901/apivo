use std::{fmt::Write, net::Ipv6Addr};

use s1post_core::WireUrl;
use url::Host;

use super::{UrlDef, UrlError};
use crate::substitute::{next_token, split_once_outside};

/// Các ký tự ASCII phải mã hóa ở từng phần, ngoài dấu cách và ký tự điều khiển.
const PATH: &str = "\"#<>?`{}";
const QUERY: &str = "\"#'<>";
const FRAGMENT: &str = "\"<>`";
const USERINFO: &str = "\"#/:;<=>?@[\\]^`{|}";
/// Bộ xử lý URL cũ mã hóa nhiều ký tự hơn, riêng `?` lọt vào path thì để nguyên.
const OLD_PATH: &str = "\"#<>`{}'^|";
const OLD_QUERY: &str = "\"#'<>!()*\\^`{|}";

/// Cách mã hóa URL khi dựng request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    /// Như Postman hiện nay.
    Standard,
    /// Người dùng tắt tự mã hóa: path và query đi nguyên văn, trừ ký tự làm hỏng dòng đầu.
    Raw,
    /// Như bộ xử lý URL cũ của Postman: mã hóa nhiều ký tự hơn và bỏ khoảng trắng ở cuối URL.
    Old,
}

impl UrlDef {
    /// URL gửi đi: thay `:ten`, thêm `http://` khi thiếu giao thức, đổi host sang punycode.
    ///
    /// `username` và `password` trong kết quả còn ở dạng mã hóa phần trăm.
    pub fn to_wire(&self, encoding: Encoding) -> Result<WireUrl, UrlError> {
        if self.host.is_none() && self.text().is_empty() {
            return Err(UrlError::Empty);
        }
        let host = self.host.as_deref().unwrap_or("");
        // `host` trong file có thể ghi kèm giao thức hoặc cổng, như `"h.com:8080"`.
        if self.port.is_none() && !host.starts_with('[') && host.contains([':', '/', '@']) {
            let mut whole = Self::parse(&self.text());
            whole.variables = self.variables.clone();
            if whole.port.is_some()
                || !whole
                    .host
                    .as_deref()
                    .unwrap_or("")
                    .contains([':', '/', '@'])
            {
                return whole.to_wire(encoding);
            }
        }

        let scheme = self.scheme()?;
        let encode = encoding != Encoding::Raw;
        let (username, password) = self.credentials(encode);
        let mut path = match self.filled_path() {
            Some(segments) => format!("/{}", segments.join("/")),
            None => "/".to_owned(),
        };
        let mut query = self.query_text();
        let mut fragment = self.hash.clone();
        match encoding {
            Encoding::Standard => {
                path = escape(&path, PATH);
                query = query.map(|query| escape(&query, QUERY));
            }
            Encoding::Old => {
                let last = fragment.as_mut().or(query.as_mut()).unwrap_or(&mut path);
                last.truncate(last.trim_end().len());
                path = escape(&path, OLD_PATH);
                query = query.map(|query| escape(&lone_percent(&query), OLD_QUERY));
            }
            Encoding::Raw => {
                path = escape_unsafe(&path, "#");
                query = query.map(|query| escape_unsafe(&query, "#"));
                if let Some((before, after)) = path.split_once('?') {
                    let after =
                        after.to_owned() + &query.map(|q| format!("?{q}")).unwrap_or_default();
                    query = Some(after);
                    path.truncate(before.len());
                }
            }
        }
        Ok(WireUrl {
            scheme,
            username,
            password,
            host: wire_host(host)?,
            port: self.wire_port()?,
            path,
            query,
            fragment: fragment.map(|hash| {
                if encode {
                    escape(&hash, FRAGMENT)
                } else {
                    escape_unsafe(&hash, "")
                }
            }),
        })
    }

    fn scheme(&self) -> Result<String, UrlError> {
        let protocol = self.protocol.as_deref().unwrap_or("");
        no_variable(protocol, "giao thức")?;
        let name = protocol
            .trim_end_matches(['/', ':'])
            .trim()
            .to_ascii_lowercase();
        match name.as_str() {
            "" => Ok("http".into()),
            "http" | "https" | "ws" | "wss" => Ok(name),
            _ => Err(UrlError::Scheme(name)),
        }
    }

    fn wire_port(&self) -> Result<Option<u16>, UrlError> {
        let port = self.port.as_deref().unwrap_or("").trim();
        if port.is_empty() {
            return Ok(None);
        }
        no_variable(port, "cổng")?;
        let digits = port.bytes().all(|b| b.is_ascii_digit());
        match port.parse() {
            Ok(number) if digits => Ok(Some(number)),
            _ => Err(UrlError::Invalid(
                "cổng phải là số từ 0 đến 65535. Nếu mật khẩu trong URL có ký tự / ? # @ thì \
                 viết thành %2F %3F %23 %40"
                    .into(),
            )),
        }
    }

    fn credentials(&self, encode: bool) -> (Option<String>, Option<String>) {
        let Some(auth) = self.auth.as_deref().filter(|auth| !auth.is_empty()) else {
            return (None, None);
        };
        let clean = |text: &str| {
            if encode {
                escape(text, USERINFO)
            } else {
                escape_unsafe(text, "")
            }
        };
        match split_once_outside(auth, ':') {
            Some((user, password)) => (Some(clean(user)), Some(clean(password))),
            None => (Some(clean(auth)), None),
        }
    }
}

fn no_variable(text: &str, part: &str) -> Result<(), UrlError> {
    match next_token(text, 0) {
        Some(token) => Err(UrlError::Invalid(format!(
            "{part} dùng biến chưa có giá trị: {}",
            &text[token]
        ))),
        None => Ok(()),
    }
}

fn wire_host(host: &str) -> Result<String, UrlError> {
    no_variable(host, "tên máy chủ")?;
    let host: String = host
        .chars()
        .filter(|c| !matches!(c, '\t' | '\n' | '\r'))
        .collect();
    if host.is_empty() {
        return Err(UrlError::Invalid("thiếu tên máy chủ".into()));
    }
    if let Some(inside) = host
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
    {
        return ipv6(inside);
    }
    if host.contains(':') {
        // `http://::1:3000/`: đọc được địa chỉ nên không bắt người dùng thêm ngoặc.
        return ipv6(&host);
    }
    if let Some(bad) = host
        .chars()
        .find(|c| c.is_whitespace() || "{}".contains(*c))
    {
        return Err(bad_character(bad));
    }
    match Host::parse(&host) {
        Ok(Host::Domain(name)) => Ok(name),
        Ok(Host::Ipv4(address)) => Ok(address.to_string()),
        Ok(Host::Ipv6(address)) => ipv6(&address.to_string()),
        // Tên sai chuẩn nhưng không làm hỏng request, như `256.1.1.1`: để bước tra DNS báo lỗi.
        Err(_) => match host.chars().find(|c| !is_harmless(*c)) {
            Some(bad) => Err(bad_character(bad)),
            None => Ok(host.to_ascii_lowercase()),
        },
    }
}

fn is_harmless(c: char) -> bool {
    c.is_ascii_alphanumeric() || "-._~!$&'()*+,;=".contains(c)
}

fn bad_character(c: char) -> UrlError {
    UrlError::Invalid(format!("tên máy chủ có ký tự không dùng được: {c:?}"))
}

/// Nhận cả phần chỉ card mạng của địa chỉ nội bộ, như `fe80::1%en0`; trong URL nó viết là `%25en0`.
fn ipv6(text: &str) -> Result<String, UrlError> {
    let (address, zone) = match text.split_once('%') {
        Some((address, zone)) => (address, Some(zone.strip_prefix("25").unwrap_or(zone))),
        None => (text, None),
    };
    let good_zone = |zone: &str| !zone.is_empty() && zone.chars().all(is_harmless);
    match address.parse::<Ipv6Addr>() {
        Ok(address) if zone.is_none_or(good_zone) => {
            // `Display` của Rust viết `::ffff:1.2.3.4`; chuẩn URL viết toàn bộ bằng số hex.
            let shown = match address.to_ipv4_mapped() {
                Some(_) => {
                    let [.., high, low] = address.segments();
                    format!("::ffff:{high:x}:{low:x}")
                }
                None => address.to_string(),
            };
            Ok(zone.map_or(shown.clone(), |zone| format!("{shown}%{zone}")))
        }
        _ => Err(UrlError::Invalid(
            "địa chỉ IPv6 không đúng. Địa chỉ phải nằm trong ngoặc vuông, như [::1]:3000".into(),
        )),
    }
}

/// Mã hóa dấu cách, ký tự điều khiển, ký tự ngoài ASCII và các ký tự trong `special`.
/// Dấu `%` để nguyên, vì không phân biệt được người dùng đã mã hóa sẵn hay chưa.
fn escape(text: &str, special: &str) -> String {
    escape_bytes(text, |byte| {
        !byte.is_ascii_graphic() || special.as_bytes().contains(&byte)
    })
}

/// `%` không đứng trước hai chữ số hex thì viết thành `%25`, như bộ xử lý URL cũ làm với query.
fn lone_percent(text: &str) -> String {
    let mut parts = text.split('%');
    let mut out = parts.next().unwrap_or("").to_owned();
    for part in parts {
        let coded = part.len() >= 2 && part.bytes().take(2).all(|byte| byte.is_ascii_hexdigit());
        out.push_str(if coded { "%" } else { "%25" });
        out.push_str(part);
    }
    out
}

/// Chỉ mã hóa dấu cách, ký tự điều khiển và `special`.
fn escape_unsafe(text: &str, special: &str) -> String {
    escape_bytes(text, |byte| {
        byte <= b' ' || byte == 0x7f || special.as_bytes().contains(&byte)
    })
}

fn escape_bytes(text: &str, must_escape: impl Fn(u8) -> bool) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        let mut buffer = [0; 4];
        let encoded = c.encode_utf8(&mut buffer);
        if encoded.bytes().any(&must_escape) {
            for byte in encoded.bytes() {
                // Ghi vào `String` không bao giờ lỗi.
                let _ = write!(out, "%{byte:02X}");
            }
        } else {
            out.push(c);
        }
    }
    out
}
