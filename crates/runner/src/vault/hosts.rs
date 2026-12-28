use std::fmt;

use s1post_core::WireUrl;
use s1post_model::{Encoding, UrlDef};

/// A host allowed to receive the value: `api.example.com`, `*.example.com`, optionally with a port.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostRule {
    host: Host,
    /// `None` means any port.
    port: Option<u16>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Host {
    Any,
    Exact(String),
    /// Every subdomain, not the domain itself.
    Under(String),
}

impl HostRule {
    /// Also accepts a whole pasted address: only the host and port are used.
    pub fn parse(text: &str) -> Result<Self, String> {
        let text = text.trim();
        let rest = text.split_once("://").map_or(text, |(_, rest)| rest);
        let rest = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let rest = rest.rsplit_once('@').map_or(rest, |(_, host)| host);
        if rest == "*" {
            return Ok(Self {
                host: Host::Any,
                port: None,
            });
        }
        let (under, name) = rest
            .strip_prefix("*.")
            .map_or((false, rest), |name| (true, name));
        let wrong = || {
            format!("\"{text}\" is not a host name. Write it like api.example.com or *.example.com")
        };
        if name.is_empty() || name.contains(['*', '{', '}', ' ', ',']) {
            return Err(wrong());
        }
        let url = UrlDef::parse(&format!("http://{name}/"))
            .to_wire(Encoding::Standard)
            .map_err(|_| wrong())?;
        let host = normal(&url.host);
        if host.is_empty() {
            return Err(wrong());
        }
        Ok(Self {
            host: if under {
                Host::Under(host)
            } else {
                Host::Exact(host)
            },
            port: url.port,
        })
    }

    /// Reads the whole list. Blank lines are dropped, duplicates kept once.
    pub fn list(texts: &[String]) -> Result<Vec<Self>, String> {
        let mut rules: Vec<Self> = vec![];
        for text in texts.iter().filter(|text| !text.trim().is_empty()) {
            let rule = Self::parse(text)?;
            if !rules.contains(&rule) {
                rules.push(rule);
            }
        }
        Ok(rules)
    }

    pub fn matches(&self, url: &WireUrl) -> bool {
        let host = normal(&url.host);
        let is_same = match &self.host {
            Host::Any => true,
            Host::Exact(name) => host == *name,
            Host::Under(name) => host
                .strip_suffix(name.as_str())
                .is_some_and(|before| before.len() > 1 && before.ends_with('.')),
        };
        is_same && self.port.is_none_or(|port| port == url.effective_port())
    }
}

/// The normal form, for storing and showing again.
impl fmt::Display for HostRule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let bracketed = |name: &str| {
            if name.contains(':') {
                format!("[{name}]")
            } else {
                name.to_owned()
            }
        };
        match &self.host {
            Host::Any => f.write_str("*")?,
            Host::Exact(name) => f.write_str(&bracketed(name))?,
            Host::Under(name) => write!(f, "*.{name}")?,
        }
        match self.port {
            Some(port) => write!(f, ":{port}"),
            None => Ok(()),
        }
    }
}

/// An empty list allows every host.
pub fn allows(rules: &[HostRule], url: &WireUrl) -> bool {
    rules.is_empty() || rules.iter().any(|rule| rule.matches(url))
}

fn normal(host: &str) -> String {
    host.trim_matches(['[', ']'])
        .trim_end_matches('.')
        .to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(text: &str) -> WireUrl {
        UrlDef::parse(text).to_wire(Encoding::Standard).unwrap()
    }

    #[test]
    fn a_rule_covers_only_the_named_machine() {
        for (rule, target, expected) in [
            ("api.vi-du.vn", "https://api.vi-du.vn/a", true),
            ("api.vi-du.vn", "http://API.vi-du.vn.:81/a", true),
            ("api.vi-du.vn", "https://x.api.vi-du.vn/", false),
            ("api.vi-du.vn", "https://api.vi-du.vn.ke-xau.test/", false),
            ("api.vi-du.vn", "https://ke-xau.test/api.vi-du.vn", false),
            ("*.vi-du.vn", "https://a.b.vi-du.vn/", true),
            ("*.vi-du.vn", "https://vi-du.vn/", false),
            ("*.vi-du.vn", "https://xvi-du.vn/", false),
            ("vi-du.vn:8443", "https://vi-du.vn:8443/", true),
            ("vi-du.vn:443", "https://vi-du.vn/", true),
            ("vi-du.vn:8443", "https://vi-du.vn/", false),
            ("https://an:pw@vi-du.vn/v1?x=1", "http://vi-du.vn/", true),
            ("bücher.test", "https://xn--bcher-kva.test/", true),
            ("[::1]:80", "http://[::1]/", true),
            ("127.0.0.1", "http://127.0.0.1:9/", true),
            ("*", "http://bat-ky.test/", true),
        ] {
            let rule = HostRule::parse(rule).unwrap();
            assert_eq!(rule.matches(&url(target)), expected, "{rule} {target}");
            assert_eq!(HostRule::parse(&rule.to_string()).unwrap(), rule);
        }
    }

    #[test]
    fn a_list_keeps_one_of_each_rule() {
        let given = [
            "",
            " API.vi-du.vn ",
            "https://api.vi-du.vn/a?b",
            "*.vi-du.vn:8443",
        ];
        let rules = HostRule::list(&given.map(str::to_owned)).unwrap();
        let shown: Vec<_> = rules.iter().map(HostRule::to_string).collect();
        assert_eq!(shown, ["api.vi-du.vn", "*.vi-du.vn:8443"]);
        assert!(HostRule::list(&["a b".to_owned()]).is_err());
    }

    #[test]
    fn unclear_rules_are_refused() {
        for text in [
            "",
            "  ",
            "a.*.vn",
            "*.",
            "a b.vn",
            "{{host}}",
            "a.vn, b.vn",
            "a.vn:cong",
        ] {
            assert!(HostRule::parse(text).is_err(), "{text}");
        }
    }
}
