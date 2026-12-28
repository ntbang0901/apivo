use s1post_cookies::Cookie;
use s1post_core::{Exchange, Headers, Response, WireUrl};
use s1post_model::{Extra, Param, RequestDef, UrlDef};
use s1post_script::{CookieView, ResponseView, SendReply};
use serde_json::Value;

/// The response as scripts see it.
pub(crate) fn response(exchange: &Exchange) -> ResponseView {
    let response = exchange.response();
    ResponseView {
        status: response.status,
        // Empty when the server sent none: the JavaScript side has its own table of names.
        reason: response.reason.clone(),
        headers: response.headers.clone(),
        body: response.body.clone(),
        time_ms: exchange.total_time().as_millis() as u64,
        size: response.body_bytes,
    }
}

/// The text of the status line. HTTP/2 sends none, so the standard name of the code is used.
pub fn status_text(response: &Response) -> &str {
    match response.reason.as_str() {
        "" => reason_phrase(response.status),
        reason => reason,
    }
}

pub fn reason_phrase(status: u16) -> &'static str {
    http::StatusCode::from_u16(status)
        .ok()
        .and_then(|status| status.canonical_reason())
        .unwrap_or_default()
}

pub(crate) fn cookie(cookie: Cookie) -> CookieView {
    CookieView {
        name: cookie.name,
        value: cookie.value,
        domain: cookie.domain,
        host_only: cookie.host_only,
        path: cookie.path,
        expires: cookie.expires,
        max_age: cookie.max_age,
        secure: cookie.secure,
        http_only: cookie.http_only,
        same_site: cookie.same_site,
    }
}

pub(crate) fn reply(exchange: &Exchange, cookies: Vec<Cookie>) -> SendReply {
    SendReply {
        response: response(exchange),
        cookies: cookies.into_iter().map(cookie).collect(),
    }
}

/// The sent request as a `test` script sees it: URL as on the wire, typed headers first, generated
/// headers after them marked `system`.
pub(crate) fn request(def: &RequestDef, sent: Option<(&WireUrl, &Headers)>) -> Value {
    let mut def = def.clone();
    for header in &mut def.headers {
        // A header without value goes on the wire as an empty string, so scripts see an empty string.
        header.value.get_or_insert_default();
    }
    let Some((url, sent)) = sent else {
        return def.to_value();
    };
    let mut rest: Vec<_> = sent.iter().collect();
    let mut headers = vec![];
    for typed in &def.headers {
        if typed.disabled {
            headers.push(typed.clone());
            continue;
        }
        let value = typed.value.as_deref().unwrap_or_default();
        let same =
            |name: &str, other: &str| name.eq_ignore_ascii_case(typed.key.trim()) && other == value;
        if let Some(at) = rest.iter().position(|h| same(&h.name, &h.value)) {
            rest.remove(at);
            headers.push(typed.clone());
        }
    }
    headers.extend(rest.into_iter().map(|header| Param {
        key: header.name.clone(),
        value: Some(header.value.clone()),
        disabled: false,
        extra: Extra::from_iter([("system".to_owned(), Value::Bool(true))]),
    }));
    def.url = sent_url(url);
    def.headers = headers;
    def.to_value()
}

fn sent_url(wire: &WireUrl) -> UrlDef {
    let fragment = wire.fragment.as_ref().map(|text| format!("#{text}"));
    let after_host = wire.target() + &fragment.unwrap_or_default();
    let auth = wire.username.as_ref().map(|name| match &wire.password {
        Some(password) => format!("{name}:{password}"),
        None => name.clone(),
    });
    UrlDef {
        protocol: Some(wire.scheme.clone()),
        auth,
        host: Some(wire.bracketed_host()),
        port: wire.port.map(|port| port.to_string()),
        ..UrlDef::parse(&format!("http://h{after_host}"))
    }
}
