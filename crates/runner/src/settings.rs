use std::time::Duration;

use s1post_http::{ProxyOverride, SendOptions, TlsVersion, VersionChoice};
use s1post_model::{Encoding, PROXY_KEY, Param, Settings};
use serde_json::Value;

/// Send settings of one request, from the `protocolProfileBehavior` merged over all levels.
pub(crate) struct RequestSettings {
    pub send: SendOptions,
    pub encoding: Encoding,
    /// Send the body even with methods that usually have none, such as GET.
    pub keep_body: bool,
    /// The saved proxy, still with `{{variables}}`, so not yet in `send`.
    pub saved_proxy: Option<Box<SavedProxy>>,
}

#[derive(Clone, Default)]
pub(crate) struct SavedProxy {
    pub url: String,
    pub username: String,
    pub password: String,
}

impl SavedProxy {
    pub fn read(settings: &Settings) -> Option<Self> {
        let proxy = settings.0.get(PROXY_KEY)?;
        let part = |name| proxy.get(name).and_then(Value::as_str).unwrap_or_default();
        (part("mode") == "custom").then(|| Self {
            url: part("url").to_owned(),
            username: part("username").to_owned(),
            password: part("password").to_owned(),
        })
    }

    /// The three fields as headers, in the order declared above, to substitute the request's way.
    pub fn fields(&self) -> [Param; 3] {
        [&self.url, &self.username, &self.password].map(|text| Param {
            key: "x".into(),
            value: Some(text.clone()),
            ..Param::default()
        })
    }
}

impl RequestSettings {
    /// `base` keeps the limits set for the whole run.
    pub fn read(settings: &Settings, base: SendOptions) -> Self {
        let on = |key| flag(settings, key).unwrap_or(false);
        let is_direct = settings
            .0
            .get(PROXY_KEY)
            .and_then(|proxy| proxy.get("mode"))
            == Some(&Value::from("direct"));
        Self {
            saved_proxy: SavedProxy::read(settings).map(Box::new),
            send: SendOptions {
                proxy: is_direct.then_some(ProxyOverride::Direct),
                version: match text(settings, "protocolVersion") {
                    Some("auto") => VersionChoice::Auto,
                    Some("http2") => VersionChoice::Http2,
                    // Our own value, for the --http 2 flag.
                    Some("http2-direct") => VersionChoice::Http2Direct,
                    // HTTP/1.1 by default, even when the server speaks HTTP/2.
                    _ => VersionChoice::Http1,
                },
                verify_tls: flag(settings, "strictSSL").unwrap_or(base.verify_tls),
                follow_redirects: flag(settings, "followRedirects")
                    .unwrap_or(base.follow_redirects),
                max_redirects: number(settings, "maxRedirects").unwrap_or(base.max_redirects),
                keep_method_on_redirect: on("followOriginalHttpMethod"),
                keep_authorization_on_redirect: on("followAuthorizationHeader"),
                send_referer_on_redirect: !on("removeRefererHeaderOnRedirect"),
                lenient: on("insecureHTTPParser"),
                use_cookies: !on("disableCookies"),
                hidden_headers: hidden_headers(settings),
                disabled_tls: list(settings, "tlsDisabledProtocols")
                    .filter_map(tls_version)
                    .collect(),
                ciphers: list(settings, "tlsCipherSelection")
                    .map(str::to_owned)
                    .collect(),
                timeout: match number(settings, "requestTimeout") {
                    Some(0) => None,
                    Some(millis) => Some(Duration::from_millis(millis.into())),
                    None => base.timeout,
                },
                ..base
            },
            // Our own key. The old processor always encodes, so it overrides the auto-encoding switch.
            encoding: if text(settings, "urlProcessor") == Some("old") {
                Encoding::Old
            } else if on("disableUrlEncoding") {
                Encoding::Raw
            } else {
                Encoding::Standard
            },
            keep_body: on("disableBodyPruning"),
        }
    }
}

fn hidden_headers(settings: &Settings) -> Vec<String> {
    let Some(Value::Object(headers)) = settings.0.get("disabledSystemHeaders") else {
        return vec![];
    };
    headers
        .iter()
        .filter(|(_, off)| truth(off) == Some(true))
        .map(|(name, _)| name.to_ascii_lowercase())
        .collect()
}

fn tls_version(name: &str) -> Option<TlsVersion> {
    match name {
        "TLSv1" | "TLSv1_0" => Some(TlsVersion::Tls10),
        "TLSv1_1" => Some(TlsVersion::Tls11),
        "TLSv1_2" => Some(TlsVersion::Tls12),
        "TLSv1_3" => Some(TlsVersion::Tls13),
        // SSLv2 and SSLv3 are never used, so there is nothing to turn off.
        _ => None,
    }
}

fn flag(settings: &Settings, key: &str) -> Option<bool> {
    settings.0.get(key).and_then(truth)
}

/// Some old files write `"true"` instead of `true`.
fn truth(value: &Value) -> Option<bool> {
    match value {
        Value::Bool(on) => Some(*on),
        Value::String(text) => text.parse().ok(),
        _ => None,
    }
}

fn text<'a>(settings: &'a Settings, key: &str) -> Option<&'a str> {
    settings.0.get(key)?.as_str()
}

fn number(settings: &Settings, key: &str) -> Option<u32> {
    match settings.0.get(key)? {
        Value::Number(number) => number.as_u64()?.try_into().ok(),
        Value::String(text) => text.parse().ok(),
        _ => None,
    }
}

fn list<'a>(settings: &'a Settings, key: &str) -> impl Iterator<Item = &'a str> {
    settings
        .0
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use serde_json::json;

    use super::*;

    fn read(value: serde_json::Value) -> RequestSettings {
        let settings = Settings(value.as_object().unwrap().clone());
        RequestSettings::read(&settings, SendOptions::default())
    }

    #[test]
    fn defaults_match_postman() {
        let settings = read(json!({}));
        assert_eq!(settings.send.version, VersionChoice::Http1);
        assert!(settings.send.verify_tls && settings.send.follow_redirects);
        assert!(settings.send.send_referer_on_redirect && settings.send.use_cookies);
        assert!(!settings.send.keep_method_on_redirect && !settings.send.lenient);
        assert_eq!(settings.send.max_redirects, 10);
        assert!(settings.encoding == Encoding::Standard && !settings.keep_body);
        assert!(settings.send.hidden_headers.is_empty());
    }

    #[test]
    fn reads_every_known_key() {
        let settings = read(json!({
            "strictSSL": false,
            "followRedirects": false,
            "maxRedirects": 3,
            "disableCookies": true,
            "disableBodyPruning": true,
            "disableUrlEncoding": true,
            "disabledSystemHeaders": {"User-Agent": true, "accept": false},
            "insecureHTTPParser": true,
            "followOriginalHttpMethod": true,
            "followAuthorizationHeader": true,
            "protocolVersion": "http2",
            "removeRefererHeaderOnRedirect": true,
            "tlsDisabledProtocols": ["SSLv3", "TLSv1", "TLSv1_1"],
            "tlsCipherSelection": ["AES256-SHA"],
        }));
        let send = &settings.send;
        assert!(!send.verify_tls && !send.follow_redirects && !send.use_cookies);
        assert!(
            send.lenient && send.keep_method_on_redirect && send.keep_authorization_on_redirect
        );
        assert!(!send.send_referer_on_redirect);
        assert_eq!(send.max_redirects, 3);
        assert_eq!(send.version, VersionChoice::Http2);
        assert_eq!(send.disabled_tls, [TlsVersion::Tls10, TlsVersion::Tls11]);
        assert_eq!(send.ciphers, ["AES256-SHA"]);
        assert!(settings.keep_body && settings.encoding == Encoding::Raw);
        assert_eq!(send.hidden_headers, ["user-agent"]);
    }

    #[test]
    fn the_old_url_processor_encodes_even_when_encoding_is_off() {
        let settings = read(json!({"urlProcessor": "old", "disableUrlEncoding": true}));
        assert_eq!(settings.encoding, Encoding::Old);
        let settings = read(json!({"urlProcessor": "new"}));
        assert_eq!(settings.encoding, Encoding::Standard);
    }

    #[test]
    fn a_time_limit_of_its_own_wins_and_zero_means_none() {
        let limit = |value: serde_json::Value| {
            let settings = Settings(value.as_object().unwrap().clone());
            let base = SendOptions {
                timeout: Some(Duration::from_secs(9)),
                ..SendOptions::default()
            };
            RequestSettings::read(&settings, base).send.timeout
        };
        assert_eq!(limit(json!({})), Some(Duration::from_secs(9)));
        assert_eq!(limit(json!({"requestTimeout": 0})), None);
        assert_eq!(
            limit(json!({"requestTimeout": 250})),
            Some(Duration::from_millis(250))
        );
    }

    #[test]
    fn accepts_text_where_a_flag_or_number_is_expected() {
        let settings =
            read(json!({"strictSSL": "false", "maxRedirects": "2", "followRedirects": 1}));
        assert!(!settings.send.verify_tls);
        assert_eq!(settings.send.max_redirects, 2);
        assert!(settings.send.follow_redirects);
    }

    #[test]
    fn limits_of_the_run_stay_in_force() {
        let base = SendOptions {
            timeout: Some(Duration::from_secs(3)),
            max_body: Some(10),
            max_headers: Some(20),
            ..SendOptions::default()
        };
        let send = RequestSettings::read(&Settings::default(), base).send;
        assert_eq!(send.timeout, Some(Duration::from_secs(3)));
        assert_eq!((send.max_body, send.max_headers), (Some(10), Some(20)));
    }

    #[test]
    fn protocol_version_auto_asks_the_server() {
        assert_eq!(
            read(json!({"protocolVersion": "auto"})).send.version,
            VersionChoice::Auto
        );
        assert_eq!(
            read(json!({"protocolVersion": "http1"})).send.version,
            VersionChoice::Http1
        );
        assert_eq!(
            read(json!({"protocolVersion": "http2-direct"}))
                .send
                .version,
            VersionChoice::Http2Direct
        );
    }
}
