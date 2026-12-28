use s1post_core::WireUrl;

use crate::cookie::{Cookie, CookieError, Entry};
use crate::domain;
use crate::parse::SetCookie;

/// RFC 6265 section 5.3: whether this cookie may be set from this URL.
pub(crate) fn accept(url: &WireUrl, parsed: SetCookie, now_ms: i64) -> Result<Entry, CookieError> {
    let host = url.host.to_ascii_lowercase();
    let has_domain = parsed.domain.is_some() && !parsed.host_only;
    let (domain, host_only) = match parsed.domain {
        None => (host, true),
        Some(text) => {
            let domain = domain::canonical(&text).ok_or_else(|| {
                CookieError::Rejected(format!("Domain \"{text}\" is not a valid domain name"))
            })?;
            if !domain::domain_match(&host, &domain) {
                return Err(CookieError::Rejected(format!(
                    "\"{host}\" may not set a cookie for \"{domain}\""
                )));
            }
            let shared = domain::is_public_suffix(&domain);
            // Domain=localhost from app.localhost is accepted, but only sent back to exactly localhost.
            if shared && host != domain && domain != "localhost" {
                return Err(CookieError::Rejected(format!(
                    "\"{domain}\" is a domain shared by many owners"
                )));
            }
            let host_only =
                shared || domain::is_ip(&domain) || (parsed.host_only && host == domain);
            (domain, host_only)
        }
    };
    let cookie = Cookie {
        host_only,
        domain,
        path: match &parsed.path {
            Some(path) => path.clone(),
            None => domain::default_path(&url.path).into(),
        },
        name: parsed.name,
        value: parsed.value,
        expires: None,
        max_age: parsed.max_age,
        secure: parsed.secure,
        http_only: parsed.http_only,
        same_site: parsed.same_site,
        created: 0,
    };
    check_prefix(url, &cookie, has_domain, parsed.path.as_deref())?;
    Ok(Entry::new(cookie, now_ms, parsed.expires_ms))
}

/// The `__Secure-` and `__Host-` prefixes of RFC 6265bis: the cookie name itself commits to how it is set.
fn check_prefix(
    url: &WireUrl,
    cookie: &Cookie,
    has_domain: bool,
    path: Option<&str>,
) -> Result<(), CookieError> {
    let starts = |text: &str, prefix: &str| {
        text.get(..prefix.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
    };
    let refuse = |why: &str| Err(CookieError::Rejected(why.into()));
    if cookie.name.is_empty() {
        // Sent out, `Cookie: __Host-a` looks exactly like a prefixed cookie.
        if starts(&cookie.value, "__Secure-") || starts(&cookie.value, "__Host-") {
            return refuse("a cookie with no name has a value starting with __Secure- or __Host-");
        }
        return Ok(());
    }
    let secure = cookie.secure && domain::is_secure(url, &url.host.to_ascii_lowercase());
    if starts(&cookie.name, "__Secure-") && !secure {
        return refuse("a name starting with __Secure- needs Secure and https");
    }
    if starts(&cookie.name, "__Host-") && !(secure && !has_domain && path == Some("/")) {
        return refuse("a name starting with __Host- needs Secure, Path=/, no Domain and https");
    }
    Ok(())
}
