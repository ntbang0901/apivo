use std::{fmt::Write, net::Ipv6Addr};

use s1post_core::WireUrl;
use url::Host;

use super::{UrlDef, UrlError};
use crate::substitute::{next_token, split_once_outside};

/// The ASCII characters to encode in each part, besides spaces and control characters.
const PATH: &str = "\"#<>?`{}";
const QUERY: &str = "\"#'<>";
const FRAGMENT: &str = "\"<>`";
const USERINFO: &str = "\"#/:;<=>?@[\\]^`{|}";
/// The legacy URL processor encodes more characters; only a `?` slipping into the path stays as is.
const OLD_PATH: &str = "\"#<>`{}'^|";
const OLD_QUERY: &str = "\"#'<>!()*\\^`{|}";

/// How to encode a URL when building the request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    /// The current rules.
    Standard,
    /// The user turned auto encoding off: path and query go verbatim, except what would break the request line.
    Raw,
    /// The legacy URL processor: encodes more characters and drops spaces at the end of the URL.
    Old,
}

impl UrlDef {
    /// The URL to send: `:name` replaced, `http://` added when the protocol is missing, host turned into punycode.
    ///
    /// `username` and `password` in the result are still percent-encoded.
    pub fn to_wire(&self, encoding: Encoding) -> Result<WireUrl, UrlError> {
        if self.host.is_none() && self.text().is_empty() {
            return Err(UrlError::Empty);
        }
        let host = self.host.as_deref().unwrap_or("");
        // `host` in a file may include the protocol or port, as in `"h.com:8080"`.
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
        no_variable(protocol, "the protocol")?;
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
        no_variable(port, "the port")?;
        let digits = port.bytes().all(|b| b.is_ascii_digit());
        match port.parse() {
            Ok(number) if digits => Ok(Some(number)),
            _ => Err(UrlError::Invalid(
                "the port must be a number from 0 to 65535. If the password in the URL has / ? # @, \
                 write them as %2F %3F %23 %40"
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
            "{part} uses a variable with no value: {}",
            &text[token]
        ))),
        None => Ok(()),
    }
}

fn wire_host(host: &str) -> Result<String, UrlError> {
    no_variable(host, "the host name")?;
    let host: String = host
        .chars()
        .filter(|c| !matches!(c, '\t' | '\n' | '\r'))
        .collect();
    if host.is_empty() {
        return Err(UrlError::Invalid("the host name is missing".into()));
    }
    if let Some(inside) = host
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
    {
        return ipv6(inside);
    }
    if host.contains(':') {
        // `http://::1:3000/`: the address is readable, so do not make the user add brackets.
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
        // A name that breaks the rules but does not break the request, like `256.1.1.1`: let DNS report it.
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
    UrlError::Invalid(format!(
        "the host name has a character that cannot be used: {c:?}"
    ))
}

/// Also accepts the zone of a link-local address, as in `fe80::1%en0`; a URL writes it `%25en0`.
fn ipv6(text: &str) -> Result<String, UrlError> {
    let (address, zone) = match text.split_once('%') {
        Some((address, zone)) => (address, Some(zone.strip_prefix("25").unwrap_or(zone))),
        None => (text, None),
    };
    let good_zone = |zone: &str| !zone.is_empty() && zone.chars().all(is_harmless);
    match address.parse::<Ipv6Addr>() {
        Ok(address) if zone.is_none_or(good_zone) => {
            // Rust's `Display` writes `::ffff:1.2.3.4`; the URL standard writes it all in hex.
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
            "invalid IPv6 address. The address must be in square brackets, as in [::1]:3000".into(),
        )),
    }
}

/// Encodes spaces, control characters, non-ASCII and the characters in `special`.
/// `%` is left alone, because there is no telling whether the user already encoded it.
fn escape(text: &str, special: &str) -> String {
    escape_bytes(text, |byte| {
        !byte.is_ascii_graphic() || special.as_bytes().contains(&byte)
    })
}

/// A `%` not followed by two hex digits is written `%25`, as the legacy URL processor does with the query.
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

/// Encodes only spaces, control characters and `special`.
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
                // Writing into a `String` never fails.
                let _ = write!(out, "%{byte:02X}");
            }
        } else {
            out.push(c);
        }
    }
    out
}
