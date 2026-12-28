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

/// Must be encoded in the query. `%` is left alone since the user may have encoded already, as when the app sends.
const QUERY: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'&')
    .add(b'\'')
    .add(b'<')
    .add(b'>');
const QUERY_NAME: &AsciiSet = &QUERY.add(b'=');

/// What a request takes from the collection and folders holding it.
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

/// One request from the `###` line to the end of the body.
pub(super) fn text(item: &Item, inherited: &Inherited) -> String {
    let request = &item.request;
    let mut lines = vec![format!("### {}", one_line(&item.name))];
    lines.extend(directives(&item.settings.over(&inherited.settings)));
    let mut headers: Vec<(String, String)> = vec![];
    for header in &request.headers {
        let value = header.value.as_deref().unwrap_or_default();
        match header.disabled {
            true => lines.push(format!(
                "# Disabled: header {}: {}",
                one_line(&header.key),
                one_line(value)
            )),
            false => headers.push((one_line(&header.key), one_line(value))),
        }
    }
    for param in request.url.query.iter().filter(|param| param.disabled) {
        let value = param.value.as_deref().unwrap_or_default();
        lines.push(format!(
            "# Disabled: param {}={}",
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

/// Scripts written for `pm.*` and check tables are only kept as comments. A table is written as each check in words,
/// not the code it generates.
fn scripts(item: &Item) -> Vec<String> {
    let (scripts, checks) = split_events(&item.events, &item.responses);
    let mut lines = vec![];
    for (when, source) in [
        ("Pre-request", scripts.before_request),
        ("Post-response", scripts.after_response),
    ] {
        if source.is_empty() {
            continue;
        }
        lines.push(format!(
            "# {when} script written for pm.*, which a .http file cannot run:"
        ));
        lines.extend(source.lines().map(|line| format!("#   {line}")));
    }
    if !checks.is_empty() {
        lines.push("# Post-response checks, which a .http file cannot run:".into());
    }
    for row in &checks {
        let off = if row.enabled { "" } else { "(disabled) " };
        let title = one_line(&describe_check(row, &[]).title);
        lines.push(format!("#   {off}{title}"));
    }
    lines
}

/// The URL with `:name` segments replaced, without spaces since the request line breaks there.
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

/// Spaces inside `{{ }}` are part of the variable name and are kept.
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

/// Whether `authorize` writes field `name` of auth type `kind`.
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
            // A space makes the reader split name and password wrongly; variables must be left for the reader to encode.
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

/// A single word after `Basic` is read as already encoded, so an empty password needs the colon.
fn login(scheme: &str, user: &str, password: &str) -> String {
    let gap = if password.is_empty() { ":" } else { " " };
    format!("{scheme} {user}{gap}{password}")
}

/// Auth beats a hand-written header of the same name, as when the app sends.
fn set_header(headers: &mut Vec<(String, String)>, name: String, value: String) {
    headers.retain(|(old, _)| !old.eq_ignore_ascii_case(&name));
    headers.push((name, value));
}

/// Put a param into the URL, replacing one of the same name, as when the app sends.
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
