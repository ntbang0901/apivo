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

/// Người dùng đổi mạng trong lúc app đang mở thì chậm nhất chừng này là thấy.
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
        // Biến môi trường và macOS áp cho mọi request, nên không được chặn việc thử server
        // đang chạy ngay trên máy. Quy tắc tự đặt thì làm đúng như đã ghi.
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

    /// Quy tắc khớp nhưng có tên trong danh sách bỏ qua thì xét tiếp quy tắc sau, giống Postman.
    fn by_rule(&self, url: &WireUrl) -> Option<Proxy> {
        let (_, rule) = self.rules.iter().find(|(patterns, rule)| {
            any_matches(patterns, url) && !bypasses(&rule.bypass, url, Style::Exact)
        })?;
        Some(Proxy {
            kind: rule.kind,
            host: rule.host.trim_matches(['[', ']']).to_owned(),
            port: rule.port,
            username: rule.username.clone(),
            password: rule.password.clone(),
            tunnel: rule.tunnel,
        })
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
