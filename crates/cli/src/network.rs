//! Đổi các cờ về mạng thành cấu hình của engine.

use std::{path::Path, time::Duration};

use anyhow::{Context, Result, anyhow, bail};
use percent_encoding::percent_decode_str;
use s1post_http::{
    CertSource, ClientCert, ClientConfig, ProxyConfig, ProxyKind, ProxyRule, ResolveOverride,
};
use s1post_model::Settings;
use s1post_runner::{Limits, Retry};
use serde_json::{Map, Value};
use url::Url;

use crate::{args::NetworkArgs, load};

pub fn client(args: &NetworkArgs) -> Result<ClientConfig> {
    Ok(ClientConfig {
        extra_ca: args.ssl_extra_ca_certs.clone(),
        client_certs: client_certs(args)?,
        key_log: args.tls_key_log.clone(),
        proxy: ProxyConfig {
            rules: args
                .proxy
                .iter()
                .map(|text| proxy(text))
                .collect::<Result<_>>()?,
            from_environment: !args.no_proxy,
            from_system: args.system_proxy,
        },
        resolve: args
            .resolve
            .iter()
            .map(|text| resolve(text))
            .collect::<Result<_>>()?,
        cookies: None,
    })
}

fn client_certs(args: &NetworkArgs) -> Result<Vec<ClientCert>> {
    let mut certs = match &args.ssl_client_cert_list {
        Some(path) => {
            load::client_certs(&load::text(path)?).with_context(|| path.display().to_string())?
        }
        None => vec![],
    };
    if let Some(cert) = &args.ssl_client_cert {
        let source = if is_pfx(cert) {
            CertSource::Pfx(cert.clone())
        } else {
            CertSource::Pem {
                cert: cert.clone(),
                key: args.ssl_client_key.clone(),
            }
        };
        certs.push(ClientCert {
            matches: vec![],
            source,
            passphrase: args.ssl_client_passphrase.clone(),
        });
    }
    Ok(certs)
}

fn is_pfx(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("pfx") || e.eq_ignore_ascii_case("p12"))
}

/// Địa chỉ proxy viết gọn thành một URL. Thiếu giao thức thì coi là proxy HTTP.
fn proxy(text: &str) -> Result<ProxyRule> {
    let invalid = || anyhow!("địa chỉ proxy không hợp lệ: \"{text}\"");
    let url = if text.contains("://") {
        Url::parse(text)
    } else {
        Url::parse(&format!("http://{text}"))
    };
    let url = url.map_err(|_| invalid())?;
    let (kind, default_port) = match url.scheme() {
        "http" => (ProxyKind::Http, 80),
        "socks4" => (ProxyKind::Socks4, 1080),
        "socks4a" => (ProxyKind::Socks4a, 1080),
        "socks5" => (ProxyKind::Socks5, 1080),
        "socks5h" => (ProxyKind::Socks5h, 1080),
        other => bail!("không hỗ trợ proxy kiểu {other}://"),
    };
    let host = url.host_str().filter(|host| !host.is_empty());
    let decode = |text: &str| percent_decode_str(text).decode_utf8_lossy().into_owned();
    Ok(ProxyRule {
        matches: vec![],
        bypass: vec![],
        kind,
        host: host
            .ok_or_else(invalid)?
            .trim_matches(['[', ']'])
            .to_owned(),
        port: url.port().unwrap_or(default_port),
        username: (!url.username().is_empty()).then(|| decode(url.username())),
        password: url.password().map(decode),
        tunnel: false,
    })
}

fn resolve(text: &str) -> Result<ResolveOverride> {
    let read = || {
        let mut parts = text.splitn(3, ':');
        let host = parts.next().filter(|host| !host.is_empty())?;
        let port = match parts.next()? {
            "*" => None,
            port => Some(port.parse().ok()?),
        };
        let address = parts.next()?.trim_matches(['[', ']']).parse().ok()?;
        Some(ResolveOverride {
            host: host.to_owned(),
            port,
            address,
        })
    };
    read().with_context(|| {
        format!(
            "--resolve cần dạng host:cổng:ip, ví dụ api.test:443:127.0.0.1, không phải \"{text}\""
        )
    })
}

/// Cài đặt cho cả lần chạy. Cài đặt riêng của collection và request vẫn thắng.
pub fn settings(args: &NetworkArgs) -> Settings {
    let mut settings = Map::new();
    let mut set = |key: &str, value: Value| settings.insert(key.to_owned(), value);
    if args.insecure {
        set("strictSSL", false.into());
    }
    if args.ignore_redirects {
        set("followRedirects", false.into());
    }
    if let Some(max) = args.max_redirects {
        set("maxRedirects", max.into());
    }
    if args.no_cookies {
        set("disableCookies", true.into());
    }
    if let Some(version) = &args.http {
        let version = match version.as_str() {
            "1" => "http1",
            // Người gõ cờ này muốn đúng HTTP/2, kể cả với http://. Trong collection thì "http2"
            // chỉ có nghĩa với https://.
            "2" => "http2-direct",
            other => other,
        };
        set("protocolVersion", version.into());
    }
    Settings(settings)
}

/// Số 0 nghĩa là không giới hạn, giống Newman.
pub fn limits(args: &NetworkArgs, total: Option<Duration>) -> Limits {
    let some = |limit: Option<Duration>| limit.filter(|limit| !limit.is_zero());
    Limits {
        total: some(total),
        request: some(args.timeout_request),
        script: some(args.timeout_script),
    }
}

/// `on_error_status` coi mã từ 400 trở lên là hỏng, dành cho request không có test nào.
pub fn retry(args: &NetworkArgs, on_error_status: bool) -> Option<Retry> {
    (args.retry > 0).then_some(Retry {
        times: args.retry,
        wait: args.retry_delay,
        on_error_status,
    })
}

#[cfg(test)]
mod tests {
    use clap::Parser;
    use serde_json::json;

    use super::*;
    use crate::args::{Cli, Command};

    fn network(flags: &[&str]) -> NetworkArgs {
        let all = ["s1post", "run", "c.json"].iter().chain(flags);
        match Cli::try_parse_from(all).unwrap().command {
            Command::Run(args) => args.network,
            Command::Send(_) => unreachable!(),
        }
    }

    #[test]
    fn flags_become_settings_of_the_run() {
        assert_eq!(settings(&network(&[])), Settings::default());
        let flags = [
            "-k",
            "--ignore-redirects",
            "--max-redirects",
            "3",
            "--no-cookies",
            "--http",
            "2",
        ];
        assert_eq!(
            Value::from(settings(&network(&flags)).0),
            json!({
                "strictSSL": false,
                "followRedirects": false,
                "maxRedirects": 3,
                "disableCookies": true,
                "protocolVersion": "http2-direct",
            })
        );
    }

    #[test]
    fn a_limit_of_zero_means_no_limit() {
        let flags = ["--timeout-request", "0", "--timeout-script", "2s"];
        let limits = limits(&network(&flags), Some(Duration::ZERO));
        assert_eq!(limits.total, None);
        assert_eq!(limits.request, None);
        assert_eq!(limits.script, Some(Duration::from_secs(2)));
    }

    #[test]
    fn proxies_are_read_from_one_address() {
        let rule = proxy("http://a%40b:m%3At@proxy.test:3128").unwrap();
        assert_eq!((rule.kind, rule.port), (ProxyKind::Http, 3128));
        assert_eq!(rule.host, "proxy.test");
        assert_eq!(rule.username.as_deref(), Some("a@b"));
        assert_eq!(rule.password.as_deref(), Some("m:t"));

        for (text, kind, host, port) in [
            ("127.0.0.1:8080", ProxyKind::Http, "127.0.0.1", 8080),
            ("http://p.test", ProxyKind::Http, "p.test", 80),
            ("socks5://p.test", ProxyKind::Socks5, "p.test", 1080),
            ("socks5h://[::1]:9", ProxyKind::Socks5h, "::1", 9),
            ("socks4a://p.test:1", ProxyKind::Socks4a, "p.test", 1),
        ] {
            let rule = proxy(text).unwrap();
            assert_eq!(
                (rule.kind, rule.host.as_str(), rule.port),
                (kind, host, port)
            );
            assert_eq!(rule.username, None);
        }
        for text in ["", "ftp://p.test", "http://", "socks5://p.test:99999"] {
            assert!(proxy(text).is_err(), "{text}");
        }
    }

    #[test]
    fn a_host_can_be_forced_to_an_address() {
        for (text, port, address) in [
            ("api.test:443:127.0.0.1", Some(443), "127.0.0.1"),
            ("api.test:*:::1", None, "::1"),
            ("api.test:80:[::1]", Some(80), "::1"),
        ] {
            let forced = resolve(text).unwrap();
            assert_eq!(forced.host, "api.test");
            assert_eq!(forced.port, port);
            assert_eq!(forced.address.to_string(), address);
        }
        for text in [
            "api.test",
            "api.test:443",
            "api.test:x:1.2.3.4",
            "a:1:b",
            ":1:::1",
        ] {
            assert!(resolve(text).is_err(), "{text}");
        }
    }

    #[test]
    fn certificates_for_some_hosts_come_before_the_one_for_all() {
        let dir = tempfile::tempdir().unwrap();
        let list = dir.path().join("list.json");
        std::fs::write(
            &list,
            r#"[{"matches": ["https://a.test/*"], "cert": {"src": "a"}}]"#,
        )
        .unwrap();
        let flags = [
            "--ssl-client-cert",
            "all.P12",
            "--ssl-client-cert-list",
            list.to_str().unwrap(),
        ];
        let certs = client(&network(&flags)).unwrap().client_certs;
        assert_eq!(certs.len(), 2);
        assert_eq!(certs[0].matches, ["https://a.test/*"]);
        assert!(certs[1].matches.is_empty());
        assert!(matches!(&certs[1].source, CertSource::Pfx(path) if path.ends_with("all.P12")));
    }

    #[test]
    fn proxies_of_the_shell_are_used_unless_refused() {
        assert!(client(&network(&[])).unwrap().proxy.from_environment);
        assert!(
            !client(&network(&["--no-proxy"]))
                .unwrap()
                .proxy
                .from_environment
        );
        assert!(
            client(&network(&["--system-proxy"]))
                .unwrap()
                .proxy
                .from_system
        );
    }
}
