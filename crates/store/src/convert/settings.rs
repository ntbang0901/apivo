use s1post_model::{PROXY_KEY, Settings};
use serde_json::{Map, Value};

use crate::{HttpChoice, SendSettings, UrlRules};

/// How to send, as `protocolProfileBehavior` in the collection format, which is what the engine
/// reads.
pub fn to_model(doc: &SendSettings) -> Settings {
    let mut map = doc.other.clone();
    let mut put = |key: &str, value: Option<Value>| {
        if let Some(value) = value {
            map.insert(key.to_owned(), value);
        }
    };
    let not = |on: Option<bool>| on.map(|on| Value::Bool(!on));
    let texts = |list: &[String]| (!list.is_empty()).then(|| list.iter().cloned().collect());
    put(
        "protocolVersion",
        doc.http_version.map(|version| {
            match version {
                HttpChoice::Http1 => "http1",
                HttpChoice::Http2 => "http2",
                HttpChoice::Auto => "auto",
            }
            .into()
        }),
    );
    put("strictSSL", doc.verify_tls.map(Value::Bool));
    put("followRedirects", doc.follow_redirects.map(Value::Bool));
    put("maxRedirects", doc.max_redirects.map(Value::from));
    put("followOriginalHttpMethod", doc.keep_method.map(Value::Bool));
    put(
        "followAuthorizationHeader",
        doc.keep_authorization.map(Value::Bool),
    );
    put("removeRefererHeaderOnRedirect", not(doc.send_referer));
    // Our own key: the collection format does not record the choice of URL handling.
    put(
        "urlProcessor",
        doc.url_rules.map(|rules| {
            match rules {
                UrlRules::New => "new",
                UrlRules::Old => "old",
            }
            .into()
        }),
    );
    put("disableUrlEncoding", not(doc.encode_url));
    put("disableCookies", not(doc.use_cookies));
    put("disableBodyPruning", doc.always_send_body.map(Value::Bool));
    put("insecureHTTPParser", doc.lenient_parsing.map(Value::Bool));
    put(
        "tlsPreferServerCiphers",
        doc.server_cipher_order.map(Value::Bool),
    );
    put("requestTimeout", doc.timeout_ms.map(Value::from));
    put(
        PROXY_KEY,
        doc.proxy
            .as_ref()
            .and_then(|proxy| serde_json::to_value(proxy).ok()),
    );
    put("tlsDisabledProtocols", texts(&doc.disabled_tls));
    put("tlsCipherSelection", texts(&doc.ciphers));
    put(
        "disabledSystemHeaders",
        (!doc.hidden_headers.is_empty()).then(|| {
            doc.hidden_headers
                .iter()
                .map(|name| (name.clone(), Value::Bool(true)))
                .collect::<Map<_, _>>()
                .into()
        }),
    );
    Settings(map)
}

pub(super) fn from_model(settings: &Settings) -> SendSettings {
    let mut rest = settings.0.clone();
    // Not taken from a file: someone else's collection must not route requests through their
    // machine.
    rest.shift_remove(PROXY_KEY);
    // A value of an unexpected shape is left in the remainder, without guessing.
    let mut flag = |key: &str| {
        let on = match rest.get(key)? {
            Value::Bool(on) => *on,
            Value::String(text) => text.parse().ok()?,
            _ => return None,
        };
        rest.shift_remove(key);
        Some(on)
    };
    let mut doc = SendSettings {
        verify_tls: flag("strictSSL"),
        follow_redirects: flag("followRedirects"),
        keep_method: flag("followOriginalHttpMethod"),
        keep_authorization: flag("followAuthorizationHeader"),
        send_referer: flag("removeRefererHeaderOnRedirect").map(|on| !on),
        encode_url: flag("disableUrlEncoding").map(|on| !on),
        use_cookies: flag("disableCookies").map(|on| !on),
        always_send_body: flag("disableBodyPruning"),
        lenient_parsing: flag("insecureHTTPParser"),
        server_cipher_order: flag("tlsPreferServerCiphers"),
        ..SendSettings::default()
    };
    let mut number = |key: &str| {
        let number = match rest.get(key)? {
            Value::Number(number) => number.as_u64()?.try_into().ok()?,
            Value::String(text) => text.parse().ok()?,
            _ => return None,
        };
        rest.shift_remove(key);
        Some(number)
    };
    doc.max_redirects = number("maxRedirects");
    doc.timeout_ms = number("requestTimeout");
    doc.url_rules = match rest.get("urlProcessor").and_then(Value::as_str) {
        Some("new") => Some(UrlRules::New),
        Some("old") => Some(UrlRules::Old),
        _ => None,
    };
    if doc.url_rules.is_some() {
        rest.shift_remove("urlProcessor");
    }
    let version = match rest.get("protocolVersion").and_then(Value::as_str) {
        Some("http1") => Some(HttpChoice::Http1),
        Some("http2") => Some(HttpChoice::Http2),
        Some("auto") => Some(HttpChoice::Auto),
        _ => None,
    };
    if version.is_some() {
        doc.http_version = version;
        rest.shift_remove("protocolVersion");
    }
    let mut texts = |key: &str| {
        let list: Option<Vec<String>> = rest
            .get(key)?
            .as_array()?
            .iter()
            .map(|item| item.as_str().map(str::to_owned))
            .collect();
        let list = list?;
        rest.shift_remove(key);
        Some(list)
    };
    doc.disabled_tls = texts("tlsDisabledProtocols").unwrap_or_default();
    doc.ciphers = texts("tlsCipherSelection").unwrap_or_default();
    if let Some(Value::Object(headers)) = rest.get("disabledSystemHeaders") {
        doc.hidden_headers = headers
            .iter()
            .filter(|(_, off)| **off == Value::Bool(true))
            .map(|(name, _)| name.to_ascii_lowercase())
            .collect();
        rest.shift_remove("disabledSystemHeaders");
    }
    doc.other = rest;
    doc
}
