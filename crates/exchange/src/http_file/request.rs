use s1post_core::APP_NAME;
use s1post_store::{Field, RequestDoc, Scripts};

use super::{
    auth, body,
    parse::{Block, Code},
};
use crate::{
    Beside, Bundle,
    foreign::{self, Sample},
    script::{Dialect, translate_scripts},
};

const METHODS: [&str; 12] = [
    "GET",
    "POST",
    "PUT",
    "PATCH",
    "DELETE",
    "HEAD",
    "OPTIONS",
    "CONNECT",
    "TRACE",
    "GRAPHQL",
    "WEBSOCKET",
    "GRPC",
];

/// Method và địa chỉ của dòng đầu. Không ghi method là GET.
pub(super) fn request_line(line: &str) -> (&str, &str) {
    let line = match line.rsplit_once(' ') {
        Some((start, version)) if version.starts_with("HTTP/") => start.trim_end(),
        _ => line,
    };
    match line.split_once(char::is_whitespace) {
        Some((method, url)) if METHODS.contains(&method) => (method, url.trim()),
        _ => ("GET", line),
    }
}

pub(super) fn read(
    block: &Block,
    name: &str,
    at: &str,
    beside: &dyn Beside,
    bundle: &mut Bundle,
) -> RequestDoc {
    let (method, url) = request_line(&block.request_line);
    // `GRPC` was already ruled out by the caller.
    let is_graphql = method == "GRAPHQL";
    let method = if is_graphql { "POST" } else { method };
    let mut doc = foreign::request_to(name, method, url);
    // Đường dẫn kiểu `GET /users` dựa vào header `Host`.
    if doc.url.starts_with('/')
        && let Some((_, host)) = block
            .headers
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case("host"))
    {
        doc.url = format!("http://{host}{}", doc.url);
    }
    doc.headers = block
        .headers
        .iter()
        .filter(|(name, _)| !name.eq_ignore_ascii_case("x-request-type"))
        .map(|(name, value)| Field::new(name, value))
        .collect();
    let header = |wanted: &str| {
        let found = block
            .headers
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(wanted));
        found.map_or("", |(_, value)| value.as_str())
    };
    if let Some(auth) = auth::read(header("authorization")) {
        doc.auth = Some(auth);
        doc.headers
            .retain(|header| !header.name.eq_ignore_ascii_case("authorization"));
    }
    let mut lost = vec![];
    let graphql = is_graphql || header("x-request-type").eq_ignore_ascii_case("graphql");
    doc.body = match graphql {
        true => body::graphql(&block.body),
        false => body::read(&block.body, header("content-type"), beside, &mut lost),
    };
    body::drop_boundary_header(&doc.body, &mut doc.headers);
    doc.scripts = Scripts {
        before_request: script(&block.before, beside, &mut lost),
        after_response: script(&block.after, beside, &mut lost),
    };
    translate_scripts(&mut doc.scripts, Dialect::JetBrains, at, bundle);
    settings(block, &mut doc, &mut lost);
    if block.saves_response {
        lost.push(format!(
            "dòng >> ghi response ra file chưa có trong {APP_NAME} nên bị bỏ"
        ));
    }
    for text in lost {
        bundle.note(at, format!("{text} (dòng {})", block.line));
    }
    doc
}

fn script(codes: &[Code], beside: &dyn Beside, lost: &mut Vec<String>) -> String {
    let found: Vec<String> = codes
        .iter()
        .filter_map(|code| match code {
            Code::Inline(code) => Some(code.clone()),
            Code::File(path) => {
                let text = beside
                    .read(path.trim_start_matches("./"))
                    .ok()
                    .map(|bytes| crate::decode(&bytes).into_owned());
                if text.is_none() {
                    lost.push(format!(
                        "không đọc được file script {path}. Chọn cả thư mục chứa nó rồi nhập lại"
                    ));
                }
                text
            }
        })
        .collect();
    found.join("\n\n")
}

fn settings(block: &Block, doc: &mut RequestDoc, lost: &mut Vec<String>) {
    for (name, value) in &block.directives {
        match name.as_str() {
            "no-redirect" => doc.settings.follow_redirects = Some(false),
            "no-auto-encoding" => doc.settings.encode_url = Some(false),
            "no-cookie-jar" => doc.settings.use_cookies = Some(false),
            "timeout" => match milliseconds(value) {
                Some(timeout) => doc.settings.timeout_ms = Some(timeout),
                None => lost.push(format!("không hiểu # @timeout {value}")),
            },
            "note" | "no-log" | "connection-timeout" | "use-os-credentials" => {
                lost.push(format!("dòng # @{name} chưa có thứ tương ứng nên bị bỏ"));
            }
            _ => {}
        }
    }
}

/// Số không kèm đơn vị là giây.
fn milliseconds(value: &str) -> Option<u32> {
    let digits = value
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(value.len());
    let number: u32 = value[..digits].parse().ok()?;
    let scale = match value[digits..].trim() {
        "" | "s" => 1000,
        "ms" => 1,
        "m" => 60_000,
        _ => return None,
    };
    number.checked_mul(scale)
}

/// The messages of a `WEBSOCKET` request, separated by `===` lines.
pub(super) fn messages(
    block: &Block,
    at: &str,
    beside: &dyn Beside,
    bundle: &mut Bundle,
) -> Vec<Sample> {
    let content_type = block
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("content-type"))
        .map_or("", |(_, value)| value.as_str());
    let mime = content_type.split(';').next().unwrap_or_default().trim();
    let mut lost = vec![];
    let is_blank = |line: &&String| line.trim().is_empty();
    let found = block
        .body
        .split(|line| line.starts_with("==="))
        .filter_map(|chunk| {
            let start = chunk.iter().position(|line| !is_blank(&line))?;
            let end = chunk.iter().rposition(|line| !is_blank(&line))?;
            let body = body::read(&chunk[start..=end], content_type, beside, &mut lost);
            Some(Sample {
                name: String::new(),
                mime: mime.to_owned(),
                text: body.text,
            })
        })
        .collect();
    for text in lost {
        bundle.note(at, format!("{text} (dòng {})", block.line));
    }
    found
}
