use s1post_core::WireUrl;

use super::{
    Proxy,
    bypass::{Style, bypasses},
};
use crate::{HttpError, ProxyRule, error::tagged};

/// Proxy environment variables, read once when the client is built.
#[derive(Default)]
pub(super) struct Environment {
    http: Option<Setting>,
    https: Option<Setting>,
    no_proxy: Vec<String>,
}

/// The variable in use, with its name so the error message points at what to fix.
#[derive(Clone)]
struct Setting {
    name: String,
    value: String,
}

impl Environment {
    pub fn read(get: impl Fn(&str) -> Option<String>) -> Self {
        // Uppercase first, and https falls back to HTTP_PROXY, both for compatibility. The reference does not read
        // ALL_PROXY, so it is only used when none of the above is set.
        let any = |names: &[&str]| {
            let mut all = names
                .iter()
                .flat_map(|name| [(*name).into(), name.to_lowercase()]);
            all.find_map(|name: String| {
                let value = get(&name).filter(|value| !value.trim().is_empty())?;
                Some(Setting { name, value })
            })
        };
        let list = any(&["NO_PROXY"]).map_or_else(String::new, |setting| setting.value);
        Self {
            http: any(&["HTTP_PROXY", "ALL_PROXY"]),
            https: any(&["HTTPS_PROXY", "HTTP_PROXY", "ALL_PROXY"]),
            no_proxy: list
                .split([',', ' '])
                .map(|entry| entry.trim().to_owned())
                .filter(|entry| !entry.is_empty())
                .collect(),
        }
    }

    pub fn choose(&self, url: &WireUrl) -> Result<Option<Proxy>, HttpError> {
        let setting = if url.is_tls() {
            &self.https
        } else {
            &self.http
        };
        let Some(Setting { name, value }) = setting else {
            return Ok(None);
        };
        if bypasses(&self.no_proxy, url, Style::Suffix) {
            return Ok(None);
        }
        match ProxyRule::parse(value) {
            Ok(rule) => Ok(Some(Proxy::new(&rule))),
            Err(reason) => {
                let reason =
                    format!("the proxy address in the environment variable {name} {reason}");
                let reason = tagged(&reason, "ERR_INVALID_URL");
                Err(HttpError::InvalidRequest(reason))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn environment(pairs: &'static [(&str, &str)]) -> Environment {
        Environment::read(|name| {
            let found = pairs.iter().find(|(key, _)| *key == name);
            found.map(|(_, value)| value.to_string())
        })
    }

    fn url(scheme: &str, host: &str) -> WireUrl {
        WireUrl {
            scheme: scheme.into(),
            username: None,
            password: None,
            host: host.into(),
            port: None,
            path: "/".into(),
            query: None,
            fragment: None,
        }
    }

    fn label(environment: &Environment, scheme: &str, host: &str) -> Option<String> {
        environment
            .choose(&url(scheme, host))
            .unwrap()
            .map(|p| p.label())
    }

    #[test]
    fn picks_by_scheme_then_falls_back() {
        let env = environment(&[
            ("HTTP_PROXY", "upper:1"),
            ("http_proxy", "lower:2"),
            ("ALL_PROXY", "socks5h://all"),
            ("NO_PROXY", "skip.com, .inner.vn 10.0.0.0/8"),
        ]);
        for scheme in ["http", "https"] {
            assert_eq!(label(&env, scheme, "a.com").unwrap(), "http://upper:1");
        }
        for host in ["skip.com", "x.skip.com", "x.inner.vn", "10.1.2.3"] {
            assert_eq!(label(&env, "http", host), None, "{host}");
        }
        let env = environment(&[
            ("HTTPS_PROXY", "secure:3"),
            ("HTTP_PROXY", " "),
            ("all_proxy", "socks5h://all"),
        ]);
        assert_eq!(label(&env, "https", "a.com").unwrap(), "http://secure:3");
        assert_eq!(label(&env, "http", "a.com").unwrap(), "socks5h://all:1080");
        let none = environment(&[("HTTPS_PROXY", " ")]);
        assert_eq!(label(&none, "https", "a.com"), None);
    }

    #[test]
    fn a_bad_address_names_the_variable_but_not_the_password() {
        let env = environment(&[("http_proxy", "http://me:s3cret@h:x")]);
        let error = env.choose(&url("https", "a.com")).err().unwrap();
        let text = format!("{error} {error:?}");
        assert!(
            text.contains("http_proxy") && !text.contains("s3cret"),
            "{text}"
        );
    }
}
