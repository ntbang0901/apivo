//! The proxy set in macOS System Settings.

use std::{collections::HashMap, process::Command};

use s1post_core::WireUrl;

use super::{
    Proxy,
    bypass::{Style, bypasses},
};
use crate::ProxyKind;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Settings {
    http: Option<(String, u16)>,
    https: Option<(String, u16)>,
    socks: Option<(String, u16)>,
    exceptions: Vec<String>,
    /// Skip the proxy for names without a dot.
    skip_simple_names: bool,
}

impl Settings {
    /// Runs the `scutil` that ships with macOS: the matching system API needs unsafe code to read.
    pub fn read() -> Self {
        let output = Command::new("/usr/sbin/scutil").arg("--proxy").output();
        output.map_or_else(
            |_| Self::default(),
            |output| Self::parse(&String::from_utf8_lossy(&output.stdout)),
        )
    }

    fn parse(text: &str) -> Self {
        let mut values = HashMap::new();
        let mut exceptions = vec![];
        let mut in_exceptions = false;
        for line in text.lines().map(str::trim) {
            if line == "}" {
                in_exceptions = false;
            }
            let Some((key, value)) = line.split_once(" : ") else {
                continue;
            };
            if in_exceptions {
                exceptions.push(value.to_owned());
            } else if value.ends_with('{') {
                in_exceptions = key == "ExceptionsList";
            } else {
                values.insert(key, value);
            }
        }
        let on = |key: &str| values.get(key) == Some(&"1");
        let server = |kind: &str| {
            let host = values.get(format!("{kind}Proxy").as_str())?;
            let port = values.get(format!("{kind}Port").as_str())?.parse().ok()?;
            on(&format!("{kind}Enable")).then(|| (host.to_string(), port))
        };
        Self {
            http: server("HTTP"),
            https: server("HTTPS"),
            socks: server("SOCKS"),
            exceptions,
            skip_simple_names: on("ExcludeSimpleHostnames"),
        }
    }

    pub fn choose(&self, url: &WireUrl) -> Option<Proxy> {
        let simple = self.skip_simple_names && !url.host.contains(['.', ':']);
        if simple || bypasses(&self.exceptions, url, Style::Exact) {
            return None;
        }
        let direct = if url.is_tls() {
            &self.https
        } else {
            &self.http
        };
        let (kind, (host, port)) = match (direct, &self.socks) {
            (Some(server), _) => (ProxyKind::Http, server),
            // macOS lets a SOCKS proxy resolve names itself.
            (None, Some(server)) => (ProxyKind::Socks5h, server),
            (None, None) => return None,
        };
        Some(Proxy {
            kind,
            host: host.clone(),
            port: *port,
            username: None,
            password: None,
            tunnel: false,
            typed: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCUTIL: &str = "<dictionary> {
  ExceptionsList : <array> {
    0 : *.local
    1 : 169.254/16
    2 : skip.com
  }
  ExcludeSimpleHostnames : 1
  FTPPassive : 1
  HTTPEnable : 1
  HTTPPort : 8080
  HTTPProxy : 10.0.0.1
  HTTPSEnable : 0
  HTTPSPort : 8443
  HTTPSProxy : 10.0.0.2
  SOCKSEnable : 1
  SOCKSPort : 1080
  SOCKSProxy : fd00::1
}
";

    fn label(settings: &Settings, scheme: &str, host: &str) -> Option<String> {
        let url = WireUrl {
            scheme: scheme.into(),
            username: None,
            password: None,
            host: host.into(),
            port: None,
            path: "/".into(),
            query: None,
            fragment: None,
        };
        settings.choose(&url).map(|proxy| proxy.label())
    }

    #[test]
    fn reads_what_scutil_prints() {
        let settings = Settings::parse(SCUTIL);
        assert_eq!(
            label(&settings, "http", "a.com").unwrap(),
            "http://10.0.0.1:8080"
        );
        // The HTTPS proxy is off, so this falls through to SOCKS.
        assert_eq!(
            label(&settings, "https", "a.com").unwrap(),
            "socks5h://[fd00::1]:1080"
        );
        for host in ["x.local", "169.254.1.1", "skip.com", "printer"] {
            assert_eq!(label(&settings, "http", host), None, "{host}");
        }
        assert_eq!(Settings::parse("<dictionary> {\n}\n"), Settings::default());
    }

    #[test]
    fn reading_the_real_machine_does_not_fail() {
        Settings::read();
    }
}
