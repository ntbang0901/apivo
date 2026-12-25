use s1post_core::WireUrl;

use crate::cookie::{Cookie, CookieError, Entry};
use crate::domain;
use crate::parse::SetCookie;

/// RFC 6265 mục 5.3: cookie này có được phép đặt từ URL này không.
pub(crate) fn accept(url: &WireUrl, parsed: SetCookie, now_ms: i64) -> Result<Entry, CookieError> {
    let host = url.host.to_ascii_lowercase();
    let has_domain = parsed.domain.is_some() && !parsed.host_only;
    let (domain, host_only) = match parsed.domain {
        None => (host, true),
        Some(text) => {
            let domain = domain::canonical(&text).ok_or_else(|| {
                CookieError::Rejected(format!("Domain \"{text}\" không phải tên miền hợp lệ"))
            })?;
            if !domain::domain_match(&host, &domain) {
                return Err(CookieError::Rejected(format!(
                    "\"{host}\" không được đặt cookie cho \"{domain}\""
                )));
            }
            let shared = domain::is_public_suffix(&domain);
            // Postman nhận Domain=localhost từ app.localhost, nhưng chỉ gửi lại cho đúng localhost.
            if shared && host != domain && domain != "localhost" {
                return Err(CookieError::Rejected(format!(
                    "\"{domain}\" là tên miền dùng chung của nhiều chủ"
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

/// Tiền tố `__Secure-` và `__Host-` theo RFC 6265bis: tên cookie tự cam kết cách nó được đặt.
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
        // Gửi đi thì `Cookie: __Host-a` trông y như một cookie có tiền tố.
        if starts(&cookie.value, "__Secure-") || starts(&cookie.value, "__Host-") {
            return refuse("cookie không tên có giá trị bắt đầu bằng __Secure- hoặc __Host-");
        }
        return Ok(());
    }
    let secure = cookie.secure && domain::is_secure(url, &url.host.to_ascii_lowercase());
    if starts(&cookie.name, "__Secure-") && !secure {
        return refuse("tên bắt đầu bằng __Secure- thì phải có Secure và đi qua https");
    }
    if starts(&cookie.name, "__Host-") && !(secure && !has_domain && path == Some("/")) {
        return refuse(
            "tên bắt đầu bằng __Host- thì phải có Secure, Path=/, không có Domain và đi qua https",
        );
    }
    Ok(())
}
