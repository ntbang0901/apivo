use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

use s1post_core::WireUrl;

use super::{
    Proxy,
    bypass::{Style, bypasses},
    environment::Environment,
    system::Settings,
};
use crate::{
    HttpError, ProxyConfig, ProxyRule,
    net::normalize,
    pattern::{Pattern, any_matches},
};

/// A network change while the app is open is noticed within this time at the latest.
const FRESH: Duration = Duration::from_secs(5);

pub(crate) struct Chooser {
    rules: Vec<(Vec<Pattern>, ProxyRule)>,
    environment: Option<Environment>,
    from_system: bool,
    system: Mutex<Option<(Instant, Settings)>>,
}

impl Chooser {
    pub fn new(config: &ProxyConfig) -> Self {
        let rules = config.rules.iter().map(|rule| {
            let patterns = rule.matches.iter().map(|m| Pattern::parse(m)).collect();
            (patterns, rule.clone())
        });
        Self {
            rules: rules.collect(),
            environment: config
                .from_environment
                .then(|| Environment::read(|name| std::env::var(name).ok())),
            from_system: config.from_system,
            system: Mutex::default(),
        }
    }

    pub async fn choose(&self, url: &WireUrl) -> Result<Option<Proxy>, HttpError> {
        if let Some(proxy) = self.by_rule(url) {
            return Ok(Some(proxy));
        }
        // Environment variables and macOS apply to every request, so they must not get in the way of
        // testing a server running on this machine. Rules set by hand are followed as written.
        if is_loopback(&url.host) {
            return Ok(None);
        }
        if let Some(environment) = &self.environment
            && let Some(proxy) = environment.choose(url)?
        {
            return Ok(Some(proxy));
        }
        if self.from_system {
            return Ok(self.settings().await.choose(url));
        }
        Ok(None)
    }

    /// When a rule matches but the host is on its bypass list, the next rule is tried, as in Postman.
    fn by_rule(&self, url: &WireUrl) -> Option<Proxy> {
        let (_, rule) = self.rules.iter().find(|(patterns, rule)| {
            any_matches(patterns, url) && !bypasses(&rule.bypass, url, Style::Exact)
        })?;
        Some(Proxy::new(rule))
    }

    async fn settings(&self) -> Settings {
        let recent = |chooser: &Self| {
            let cached = chooser.system.lock().ok()?;
            let (at, settings) = cached.as_ref()?;
            (at.elapsed() < FRESH).then(|| settings.clone())
        };
        if let Some(settings) = recent(self) {
            return settings;
        }
        let read = tokio::task::spawn_blocking(Settings::read).await;
        let settings = read.unwrap_or_default();
        if let Ok(mut cached) = self.system.lock() {
            *cached = Some((Instant::now(), settings.clone()));
        }
        settings
    }
}

fn is_loopback(host: &str) -> bool {
    let host = normalize(host);
    host == "localhost"
        || host.ends_with(".localhost")
        || host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ProxyKind;

    fn rule(host: &str, bypass: &[&str]) -> ProxyRule {
        ProxyRule {
            matches: vec!["http+https://*:*/*".into()],
            bypass: bypass.iter().map(|b| b.to_string()).collect(),
            kind: ProxyKind::Http,
            host: host.into(),
            port: 1,
            username: None,
            password: None,
            tunnel: false,
        }
    }

    #[tokio::test]
    async fn first_rule_that_is_not_bypassed_wins() {
        let chooser = Chooser::new(&ProxyConfig {
            rules: vec![rule("p1", &["skip.com"]), rule("p2", &["none.com"])],
            ..ProxyConfig::default()
        });
        let url = |host: &str| WireUrl {
            scheme: "http".into(),
            username: None,
            password: None,
            host: host.into(),
            port: None,
            path: "/".into(),
            query: None,
            fragment: None,
        };
        for (host, expected) in [("a.com", "p1"), ("skip.com", "p2"), ("127.0.0.1", "p1")] {
            let proxy = chooser.choose(&url(host)).await.unwrap().unwrap();
            assert_eq!(proxy.host, expected, "{host}");
        }
    }

    #[test]
    fn loopback_is_recognised_in_every_form() {
        for host in ["localhost", "a.localhost.", "127.0.0.1", "127.9.9.9", "::1"] {
            assert!(is_loopback(host), "{host}");
        }
        assert!(!is_loopback("localhost.com"));
    }
}
