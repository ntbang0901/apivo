use base64::{Engine, engine::general_purpose::STANDARD};
use percent_encoding::{AsciiSet, CONTROLS};
use s1post_core::Auth;
use s1post_model::{Collection, Folder, Item, Settings, UrlDef};
use s1post_store::{describe_check, split_events};
use serde_json::Value;

use super::{
    body::{body, encode},
    one_line,
};

/// Phải mã hóa trong query. Dấu `%` để nguyên vì người dùng có thể đã mã hóa sẵn, như khi app gửi.
const QUERY: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'&')
    .add(b'\'')
    .add(b'<')
    .add(b'>');
const QUERY_NAME: &AsciiSet = &QUERY.add(b'=');

/// Những gì request lấy từ collection và folder chứa nó.
#[derive(Clone, Default)]
pub(super) struct Inherited {
    auth: Option<Auth>,
    settings: Settings,
}

impl Inherited {
    pub fn of(collection: &Collection) -> Self {
        Self {
            auth: collection.auth.clone(),
            settings: collection.settings.clone(),
        }
    }

    pub fn within(&self, folder: &Folder) -> Self {
        Self {
            auth: folder.auth.clone().or_else(|| self.auth.clone()),
            settings: folder.settings.over(&self.settings),
        }
    }
}

/// Một request từ dòng `###` tới hết body.
pub(super) fn text(item: &Item, inherited: &Inherited) -> String {
    let request = &item.request;
    let mut lines = vec![format!("### {}", one_line(&item.name))];
    lines.extend(directives(&item.settings.over(&inherited.settings)));
    let mut headers: Vec<(String, String)> = vec![];
    for header in &request.headers {
        let value = header.value.as_deref().unwrap_or_default();
        match header.disabled {
            true => lines.push(format!(
                "# Đang tắt: header {}: {}",
                one_line(&header.key),
                one_line(value)
            )),
            false => headers.push((one_line(&header.key), one_line(value))),
        }
    }
    for param in request.url.query.iter().filter(|param| param.disabled) {
        let value = param.value.as_deref().unwrap_or_default();
        lines.push(format!(
            "# Đang tắt: param {}={}",
            one_line(&param.key),
            one_line(value)
        ));
    }
    lines.extend(scripts(item));
    let mut url = address(&request.url);
    if let Some(auth) = request.auth.as_ref().or(inherited.auth.as_ref()) {
        authorize(auth, &mut headers, &mut url);
    }
    let body = request.body.as_ref().and_then(body);
    if let Some((Some(kind), _)) = &body
        && !headers
            .iter()
            .any(|(name, _)| name.eq_ignore_ascii_case("content-type"))
    {
        headers.push(("Content-Type".into(), kind.clone()));
    }
    lines.push(format!("{} {url}", one_line(&request.method)));
    lines.extend(
        headers
            .iter()
            .map(|(name, value)| format!("{name}: {value}")),
    );
    if let Some((_, body)) = body {
        lines.push(String::new());
        lines.push(body);
    }
    lines.join("\n") + "\n"
}

fn directives(settings: &Settings) -> Vec<String> {
    let settings = &settings.0;
    let flag = |key: &str| settings.get(key).and_then(Value::as_bool);
    let mut lines = vec![];
    if flag("followRedirects") == Some(false) {
        lines.push("# @no-redirect".into());
    }
    if flag("disableCookies") == Some(true) {
        lines.push("# @no-cookie-jar".into());
    }
    if let Some(millis) = settings.get("requestTimeout").and_then(Value::as_u64)
        && millis > 0
    {
        lines.push(format!("# @timeout {millis} ms"));
    }
    lines
}

/// Script viết cho `pm.*` và bảng kiểm tra chỉ giữ làm chú thích. Bảng thì ghi từng điều bằng chữ,
/// không ghi đoạn code mà nó sinh ra.
fn scripts(item: &Item) -> Vec<String> {
    let (scripts, checks) = split_events(&item.events, &item.responses);
    let mut lines = vec![];
    for (when, source) in [
        ("trước request", scripts.before_request),
        ("sau response", scripts.after_response),
    ] {
        if source.is_empty() {
            continue;
        }
        lines.push(format!(
            "# Script chạy {when} viết cho pm.*, file .http không chạy được:"
        ));
        lines.extend(source.lines().map(|line| format!("#   {line}")));
    }
    if !checks.is_empty() {
        lines.push("# Kiểm tra sau response, file .http không chạy được:".into());
    }
    for row in &checks {
        let off = if row.enabled { "" } else { "(đang tắt) " };
        let title = one_line(&describe_check(row, &[]).title);
        lines.push(format!("#   {off}{title}"));
    }
    lines
}

/// URL đã thay các đoạn `:ten`, không còn khoảng trắng vì dòng request cắt ở đó.
fn address(url: &UrlDef) -> String {
    let mut url = url.clone();
    for segment in url.path.iter_mut().flatten() {
        let value = segment.strip_prefix(':').and_then(|name| {
            let found = url.variables.iter().find(|one| one.key == name)?;
            found.value.as_str().filter(|value| !value.is_empty())
        });
        if let Some(value) = value {
            *segment = value.to_owned();
        }
    }
    encode_spaces(&one_line(&url.text()))
}

/// Khoảng trắng nằm trong `{{ }}` là một phần của tên biến nên giữ nguyên.
fn encode_spaces(url: &str) -> String {
    let mut encoded = String::new();
    let mut rest = url;
    while let Some((before, after)) = rest.split_once("{{")
        && let Some((name, after)) = after.split_once("}}")
    {
        encoded += &before.replace(' ', "%20");
        encoded += &format!("{{{{{name}}}}}");
        rest = after;
    }
    encoded + &rest.replace(' ', "%20")
}

/// Ô `name` của kiểu xác thực `kind` có được `authorize` ghi ra không.
pub(super) fn writes(kind: &str, name: &str) -> bool {
    match kind {
        "bearer" | "basic" | "digest" | "apikey" | "awsv4" => true,
        "oauth2" => name == "accessToken",
        _ => false,
    }
}

fn authorize(auth: &Auth, headers: &mut Vec<(String, String)>, url: &mut String) {
    let text = |name: &str| one_line(&auth.text(name).unwrap_or_default());
    let value = match auth.kind.as_str() {
        "bearer" => format!("Bearer {}", text("token")),
        "basic" => {
            let (user, password) = (text("username"), text("password"));
            // Khoảng trắng làm trình đọc tách sai tên và mật khẩu; biến thì phải để trình đọc tự mã hóa.
            match user.contains("{{") || password.contains("{{") {
                true => login("Basic", &user, &password),
                false => format!("Basic {}", STANDARD.encode(format!("{user}:{password}"))),
            }
        }
        "digest" => login("Digest", &text("username"), &text("password")),
        "awsv4" => {
            let mut value = format!("AWS {} {}", text("accessKey"), text("secretKey"));
            for (name, key) in [
                ("sessionToken", "token"),
                ("region", "region"),
                ("service", "service"),
            ] {
                if !text(name).is_empty() {
                    value += &format!(" {key}:{}", text(name));
                }
            }
            value
        }
        "oauth2" if !text("accessToken").is_empty() => {
            let token = text("accessToken");
            if text("addTokenTo") == "queryParams" {
                headers.retain(|(name, _)| !name.eq_ignore_ascii_case("authorization"));
                set_param(url, "access_token", &token);
                return;
            }
            let prefix = auth.text("headerPrefix").unwrap_or_else(|| "Bearer".into());
            one_line(&format!("{} {token}", prefix.trim()))
                .trim()
                .into()
        }
        "apikey" => {
            let (key, value) = (text("key"), text("value"));
            if text("in") == "query" {
                set_param(url, &key, &value);
            } else if !key.is_empty() {
                set_header(headers, key, value);
            }
            return;
        }
        _ => return,
    };
    set_header(headers, "Authorization".into(), value);
}

/// Một từ đứng riêng sau `Basic` được hiểu là chữ đã mã hóa, nên mật khẩu trống phải có dấu hai chấm.
fn login(scheme: &str, user: &str, password: &str) -> String {
    let gap = if password.is_empty() { ":" } else { " " };
    format!("{scheme} {user}{gap}{password}")
}

/// Xác thực thắng header viết tay cùng tên, như khi app gửi.
fn set_header(headers: &mut Vec<(String, String)>, name: String, value: String) {
    headers.retain(|(old, _)| !old.eq_ignore_ascii_case(&name));
    headers.push((name, value));
}

/// Đặt một tham số vào URL, thay cho tham số cùng tên đã có, như khi app gửi.
fn set_param(url: &mut String, name: &str, value: &str) {
    let (rest, hash) = match url.split_once('#') {
        Some((rest, hash)) => (rest, format!("#{hash}")),
        None => (url.as_str(), String::new()),
    };
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let name = encode(name, QUERY_NAME);
    let is_other = |pair: &&str| !pair.is_empty() && pair.split('=').next() != Some(name.as_str());
    let mut pairs: Vec<String> = query
        .split('&')
        .filter(is_other)
        .map(str::to_owned)
        .collect();
    pairs.push(format!("{name}={}", encode(value, QUERY)));
    *url = format!("{path}?{}{hash}", pairs.join("&"));
}
