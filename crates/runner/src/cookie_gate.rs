//! A script may only read by itself the cookies of the host its request goes to. Cookies of other
//! hosts, such as a login session on an unrelated site, need the user's permission.

use std::fmt;

use async_trait::async_trait;
use s1post_cookies::Cookie;
use s1post_core::{Scopes, value_in_request};
use s1post_model::{Encoding, UrlDef};

use crate::ScriptAsker;

/// Decides on the user's behalf. A run without one lets scripts read every cookie.
#[async_trait]
pub trait CookieGate: fmt::Debug + Send + Sync {
    /// Already allowed earlier. Asks nothing.
    fn allows(&self, asker: &ScriptAsker, host: &str) -> bool;

    /// Asks the user. `false` means no access.
    async fn ask(&self, asker: &ScriptAsker, host: &str) -> bool;
}

/// A cookie one of these hosts still receives, so a script reading it learns nothing about other sites.
pub(crate) fn is_own(cookie: &Cookie, hosts: &[String]) -> bool {
    hosts.iter().any(|host| {
        *host == cookie.domain
            || !cookie.host_only && host.ends_with(&format!(".{}", cookie.domain))
    })
}

/// The host the saved URL points to, using variables as they were before any script ran, so a script
/// changing one cannot make another site the request's host. `None` while a variable is unresolved.
pub(crate) fn saved_host(url: &str, scopes: &Scopes) -> Option<String> {
    // A variable's value may contain variables.
    const DEPTH: usize = 20;
    let mut url = url.to_owned();
    for _ in 0..DEPTH {
        let Some(start) = url.find("{{") else {
            let wire = UrlDef::parse(&url).to_wire(Encoding::Standard).ok()?;
            return Some(wire.host);
        };
        let end = start + url[start..].find("}}")?;
        let value = value_in_request(scopes.get(&url[start + 2..end])?);
        url.replace_range(start..end + 2, &value);
    }
    None
}

#[cfg(test)]
mod tests {
    use s1post_core::Scope;

    use super::*;

    #[test]
    fn the_saved_url_is_read_with_the_variables_of_the_start() {
        let scopes = Scopes {
            environment: Scope::from_iter([("goc", "https://{{may}}/v1"), ("may", "API.Shop.vn")]),
            ..Scopes::default()
        };
        let host = |url: &str| saved_host(url, &scopes);
        assert_eq!(host("{{goc}}/don").as_deref(), Some("api.shop.vn"));
        assert_eq!(host("shop.vn/don?x={{may}}").as_deref(), Some("shop.vn"));
        assert_eq!(host("{{chua_co}}/don"), None);
    }

    #[test]
    fn a_domain_cookie_of_a_parent_is_the_requests_own() {
        let cookie = |domain: &str, host_only| Cookie {
            name: "phien".into(),
            value: "1".into(),
            domain: domain.into(),
            host_only,
            path: "/".into(),
            expires: None,
            max_age: None,
            secure: false,
            http_only: false,
            same_site: None,
            created: 0,
        };
        let own = ["api.shop.vn".to_owned()];
        assert!(is_own(&cookie("api.shop.vn", true), &own));
        assert!(is_own(&cookie("shop.vn", false), &own));
        assert!(!is_own(&cookie("shop.vn", true), &own));
        assert!(!is_own(&cookie("bank.vn", false), &own));
        assert!(!is_own(&cookie("hop.vn", false), &own));
    }
}
