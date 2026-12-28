use std::fmt;

use s1post_testkit::Recorded;

/// What a request says to the server, after removing differences the server reads alike.
#[derive(PartialEq)]
pub struct Meaning {
    method: String,
    path: String,
    query: Vec<String>,
    headers: Vec<(String, String)>,
    body: Vec<Vec<u8>>,
}

impl fmt::Debug for Meaning {
    /// Bodies printed as text, so a failing test shows where they differ.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let body: Vec<_> = self
            .body
            .iter()
            .map(|part| String::from_utf8_lossy(part))
            .collect();
        write!(f, "{} {} {:?}", self.method, self.path, self.query)?;
        write!(f, "\n    {:?}\n    {body:?}", self.headers)
    }
}

impl Meaning {
    pub fn of(request: &Recorded) -> Self {
        let (path, query) = request
            .target()
            .split_once('?')
            .unwrap_or((request.target(), ""));
        let kind = request.header("content-type").unwrap_or_default();
        let boundary = kind
            .split_once("boundary=")
            .and_then(|(_, end)| end.split(';').next())
            .map(|text| text.trim_matches('"'));
        let body = if let Some(boundary) = boundary {
            parts(&request.body, boundary)
        } else if kind.starts_with("application/x-www-form-urlencoded") {
            let text = request.text();
            let mut pairs: Vec<_> = text.split('&').collect();
            // Servers read by name, so some libraries reorder fields; order within one name is
            // kept.
            pairs.sort_by_key(|pair| pair.split('=').next().map(readable));
            pairs
                .into_iter()
                .map(|pair| decode(&pair.replace('+', " ")))
                .collect()
        } else {
            vec![request.body.clone()]
        };
        Self {
            method: request.method().to_owned(),
            path: readable(path),
            query: query
                .split('&')
                .map(|pair| readable(&pair.replace('+', " ")))
                .collect(),
            headers: headers(request),
            body,
        }
    }
}

/// Only headers carrying the user's intent; the rest each library adds its own way.
fn headers(request: &Recorded) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = vec![];
    for (name, value) in &request.headers {
        let name = name.to_ascii_lowercase();
        let is_own = name.starts_with("x-") && name != "x-request-id" && name != "x-requested-with";
        if !is_own && !["content-type", "authorization", "cookie"].contains(&name.as_str()) {
            continue;
        }
        let value = match name.as_str() {
            "content-type" => plain_type(value.split("boundary=").next().unwrap_or_default()),
            // The signature changes per send; the rest is the scheme and user name.
            "authorization" if value.starts_with("Digest ") => {
                format!("Digest {}", value.contains("username=\"an\""))
            }
            _ => value.clone(),
        };
        match found.iter_mut().find(|(own, _)| *own == name) {
            Some((_, values)) => *values += &format!(", {value}"),
            None => found.push((name, value)),
        }
    }
    found.sort();
    found
}

/// Snippet text is always UTF-8, so stated or not the server reads the same.
fn plain_type(kind: &str) -> String {
    let lower = kind.to_ascii_lowercase();
    let end = lower.find("; charset=utf-8").unwrap_or(kind.len());
    kind[..end].to_owned()
}

fn decode(text: &str) -> Vec<u8> {
    let bytes = text.as_bytes();
    let mut out = vec![];
    let mut at = 0;
    while at < bytes.len() {
        let hex = text.get(at + 1..at + 3);
        match hex.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
            Some(byte) if bytes[at] == b'%' => {
                out.push(byte);
                at += 3;
            }
            _ => {
                out.push(bytes[at]);
                at += 1;
            }
        }
    }
    out
}

fn readable(text: &str) -> String {
    String::from_utf8_lossy(&decode(text)).into_owned()
}

/// Each form part becomes a line of name, file name, type, then content.
fn parts(body: &[u8], boundary: &str) -> Vec<Vec<u8>> {
    let mark = format!("--{boundary}");
    let mut out = vec![];
    let mut rest = body;
    while let Some(start) = find(rest, mark.as_bytes()) {
        rest = &rest[start + mark.len()..];
        let end = find(rest, mark.as_bytes()).unwrap_or(rest.len());
        let part = &rest[..end];
        let Some(split) = find(part, b"\r\n\r\n") else {
            break;
        };
        let head = String::from_utf8_lossy(&part[..split]);
        let content = &part[split + 4..];
        let content = content.strip_suffix(b"\r\n").unwrap_or(content);
        let mut line = describe(&head).into_bytes();
        line.extend(content);
        out.push(line);
    }
    // As with plain forms, some libraries send all text fields before files.
    out.sort_by_key(|part| part.split(|byte| *byte == b'|').next().map(<[u8]>::to_vec));
    out
}

fn describe(head: &str) -> String {
    let after = |text: &str, key: &str| {
        let rest = text.split_once(key)?.1.to_owned();
        Some(rest)
    };
    let quoted = |key: &str| {
        let value = after(head, key)?;
        let Some(value) = value.strip_prefix('"') else {
            return value.split([';', '\r']).next().map(readable);
        };
        // Quotes in names are written two ways: backslash and percent encoding.
        let value = value.replace("\\\"", "%22");
        value.split('"').next().map(readable)
    };
    let name = quoted("; name=").unwrap_or_default();
    let encoded = after(head, "filename*=").and_then(|value| {
        let value = value.split(['\r', ';']).next()?.to_owned();
        Some(readable(value.rsplit("''").next()?))
    });
    let file = encoded.or_else(|| quoted("filename="));
    let kind = head.lines().find_map(|line| {
        let (name, value) = line.split_once(": ")?;
        name.eq_ignore_ascii_case("content-type")
            .then(|| plain_type(value))
    });
    // RFC 7578: a text field without a type means `text/plain`.
    let kind = kind.filter(|kind| file.is_some() || kind != "text/plain");
    format!("{name}|{file:?}|{kind:?}|")
}

fn find(text: &[u8], wanted: &[u8]) -> Option<usize> {
    text.windows(wanted.len())
        .position(|window| window == wanted)
}
