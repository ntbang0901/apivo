use base64::{Engine, engine::general_purpose::STANDARD};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use s1post_core::Auth;
use s1post_model::{
    BodyDef, BodyMode, Collection, Event, FileSource, Folder, FormContent, Item, Listen, Settings,
    UrlDef,
};
use serde_json::Value;

const BOUNDARY: &str = "s1post-boundary";
/// Những ký tự viết thẳng được trong body của form.
const FORM: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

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
    lines.extend(scripts(&item.events));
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

fn one_line(text: &str) -> String {
    text.split(['\r', '\n'])
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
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

/// Script viết cho `pm.*`, nên chỉ giữ làm chú thích.
fn scripts(events: &[Event]) -> Vec<String> {
    let mut lines = vec![];
    for event in events {
        let when = match event.listen {
            Listen::PreRequest => "trước request",
            _ => "sau response",
        };
        lines.push(format!(
            "# Script chạy {when} viết cho pm.*, file .http không chạy được:"
        ));
        lines.extend(event.source.lines().map(|line| format!("#   {line}")));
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
    one_line(&url.text()).replace(' ', "%20")
}

fn authorize(auth: &Auth, headers: &mut Vec<(String, String)>, url: &mut String) {
    let text = |name: &str| one_line(&auth.text(name).unwrap_or_default());
    let value = match auth.kind.as_str() {
        "bearer" => format!("Bearer {}", text("token")),
        "basic" => {
            let (user, password) = (text("username"), text("password"));
            // Khoảng trắng làm trình đọc tách sai tên và mật khẩu; biến thì phải để trình đọc tự mã hóa.
            match user.contains("{{") || password.contains("{{") {
                true => format!("Basic {user} {password}"),
                false => format!("Basic {}", STANDARD.encode(format!("{user}:{password}"))),
            }
        }
        "digest" => format!("Digest {} {}", text("username"), text("password")),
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
            let prefix = auth.text("headerPrefix").unwrap_or_else(|| "Bearer".into());
            format!("{} {}", prefix.trim(), text("accessToken"))
        }
        "apikey" => {
            let (key, value) = (text("key"), text("value"));
            if text("in") == "query" {
                let mark = if url.contains('?') { '&' } else { '?' };
                url.push_str(&format!("{mark}{key}={value}"));
            } else if !key.is_empty() {
                set_header(headers, key, value);
            }
            return;
        }
        _ => return,
    };
    set_header(headers, "Authorization".into(), value);
}

/// Xác thực thắng header viết tay cùng tên, như khi app gửi.
fn set_header(headers: &mut Vec<(String, String)>, name: String, value: String) {
    headers.retain(|(old, _)| !old.eq_ignore_ascii_case(&name));
    headers.push((name, value));
}

/// Kiểu nội dung cần khai, và chữ của body. `None` khi không có gì để gửi.
fn body(body: &BodyDef) -> Option<(Option<String>, String)> {
    if body.disabled {
        return None;
    }
    let found = match body.mode.as_ref()? {
        BodyMode::Raw => {
            let kind = match body.language.as_deref() {
                Some("json") => "application/json",
                Some("xml") => "application/xml",
                Some("html") => "text/html",
                Some("javascript") => "application/javascript",
                _ => "text/plain",
            };
            (Some(kind.into()), body.raw.clone()?)
        }
        BodyMode::UrlEncoded => {
            let pairs: Vec<String> = body
                .urlencoded
                .iter()
                .filter(|param| !param.disabled)
                .map(|param| {
                    let value = param.value.as_deref().unwrap_or_default();
                    format!("{}={}", encode(&param.key), encode(value))
                })
                .collect();
            (
                Some("application/x-www-form-urlencoded".into()),
                pairs.join("&"),
            )
        }
        BodyMode::FormData => (
            Some(format!("multipart/form-data; boundary={BOUNDARY}")),
            multipart(body),
        ),
        BodyMode::File => match body.file.as_ref()? {
            FileSource::Path(path) => (None, format!("< {path}")),
            FileSource::Content(text) => (None, text.clone()),
        },
        BodyMode::GraphQl => (Some("application/json".into()), graphql(body)?),
        BodyMode::Other(_) => return None,
    };
    Some(found)
}

/// Mã hóa phần trăm, giữ nguyên `{{biến}}` để trình đọc còn thay.
fn encode(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("{{")
        && let Some((name, after)) = after.split_once("}}")
    {
        out += &utf8_percent_encode(before, FORM).to_string();
        out += &format!("{{{{{name}}}}}");
        rest = after;
    }
    out + &utf8_percent_encode(rest, FORM).to_string()
}

fn multipart(body: &BodyDef) -> String {
    let mut lines = vec![];
    for part in body.formdata.iter().filter(|part| !part.disabled) {
        let name = one_line(&part.key);
        let mut add = |file: Option<&str>, content: String| {
            lines.push(format!("--{BOUNDARY}"));
            let file = file.map(|file| format!("; filename=\"{}\"", one_line(file)));
            lines.push(format!(
                "Content-Disposition: form-data; name=\"{name}\"{}",
                file.unwrap_or_default()
            ));
            if let Some(kind) = &part.content_type {
                lines.push(format!("Content-Type: {}", one_line(kind)));
            }
            lines.push(String::new());
            lines.push(content);
        };
        match &part.content {
            FormContent::Text(text) => add(None, text.clone()),
            FormContent::Files(files) => {
                for path in files {
                    let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
                    let file = part.file_name.as_deref().unwrap_or(file);
                    add(Some(file), format!("< {path}"));
                }
            }
            FormContent::Inline(text) => {
                add(part.file_name.as_deref(), text.clone());
            }
        }
    }
    lines.push(format!("--{BOUNDARY}--"));
    lines.join("\n")
}

/// Gửi GraphQL như một body JSON, cách mà trình đọc nào cũng hiểu.
fn graphql(body: &BodyDef) -> Option<String> {
    let graphql = body.graphql.as_ref()?;
    let quoted = |text: &str| Value::from(text).to_string();
    let mut fields = vec![format!("  \"query\": {}", quoted(&graphql.query))];
    let variables = match &graphql.variables {
        // Chữ người dùng gõ có thể còn `{{biến}}` nên chưa chắc đã là JSON, ghép nguyên văn.
        Some(Value::String(text)) => text.trim().to_owned(),
        Some(Value::Null) | None => String::new(),
        Some(value) => value.to_string(),
    };
    if !variables.is_empty() {
        fields.push(format!("  \"variables\": {variables}"));
    }
    if let Some(name) = &graphql.operation_name {
        fields.push(format!("  \"operationName\": {}", quoted(name)));
    }
    Some(format!("{{\n{}\n}}", fields.join(",\n")))
}
