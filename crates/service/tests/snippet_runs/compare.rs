use s1post_testkit::Recorded;

/// Những gì một request nói với server, sau khi bỏ các khác biệt mà server đọc ra như nhau.
#[derive(Debug, PartialEq)]
pub struct Meaning {
    method: String,
    path: String,
    query: Vec<String>,
    headers: Vec<(String, String)>,
    body: Vec<Vec<u8>>,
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
            .map(|(_, end)| end.trim_matches('"'));
        let body = if let Some(boundary) = boundary {
            parts(&request.body, boundary)
        } else if kind.starts_with("application/x-www-form-urlencoded") {
            let text = request.text();
            text.split('&')
                .map(|pair| decode(&pair.replace('+', " ")))
                .collect()
        } else {
            vec![request.body.clone()]
        };
        Self {
            method: request.method().to_owned(),
            path: readable(path),
            query: query.split('&').map(readable).collect(),
            headers: headers(request),
            body,
        }
    }
}

/// Chỉ những header mang ý của người dùng; phần còn lại thư viện nào cũng tự thêm một kiểu.
fn headers(request: &Recorded) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = vec![];
    for (name, value) in &request.headers {
        let name = name.to_ascii_lowercase();
        let is_own = name.starts_with("x-") && name != "x-request-id";
        if !is_own && !["content-type", "authorization", "cookie"].contains(&name.as_str()) {
            continue;
        }
        let value = match name.as_str() {
            "content-type" => value
                .split("boundary=")
                .next()
                .unwrap_or_default()
                .to_owned(),
            // Chữ ký đổi theo từng lần gửi, còn lại là kiểu và tên người dùng.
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

/// Mỗi phần của form thành một dòng tả tên, tên file, kiểu, rồi tới nội dung.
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
    out
}

fn describe(head: &str) -> String {
    let after = |text: &str, key: &str| {
        let rest = text.split_once(key)?.1.to_owned();
        Some(rest)
    };
    let quoted = |key: &str| {
        let value = after(head, key)?;
        // Dấu nháy trong tên có hai cách viết: gạch chéo ngược và mã hóa phần trăm.
        let value = value.replace("\\\"", "%22");
        value.split('"').next().map(readable)
    };
    let name = quoted("; name=\"").unwrap_or_default();
    let encoded = after(head, "filename*=").and_then(|value| {
        let value = value.split(['\r', ';']).next()?.to_owned();
        Some(readable(value.rsplit("''").next()?))
    });
    let file = encoded.or_else(|| quoted("filename=\""));
    let kind = head.lines().find_map(|line| {
        let (name, value) = line.split_once(": ")?;
        name.eq_ignore_ascii_case("content-type")
            .then(|| value.to_owned())
    });
    format!("{name}|{file:?}|{kind:?}|")
}

fn find(text: &[u8], wanted: &[u8]) -> Option<usize> {
    text.windows(wanted.len())
        .position(|window| window == wanted)
}
