use crate::cookie::CookieError;
use crate::date;

/// The content of one `Set-Cookie` header, before looking at the URL that sent it.
pub(crate) struct SetCookie {
    pub name: String,
    pub value: String,
    /// Without the leading dot, not yet normalized.
    pub domain: Option<String>,
    /// `None` when absent or not starting with `/`.
    pub path: Option<String>,
    pub expires_ms: Option<i64>,
    pub max_age: Option<i64>,
    pub secure: bool,
    pub http_only: bool,
    pub same_site: Option<String>,
    /// Sent only to that exact host even with a `domain`. Only set on cookies copied from a jar.
    pub host_only: bool,
}

impl SetCookie {
    pub(crate) fn check(self) -> Result<Self, CookieError> {
        if self.name.is_empty() && self.value.is_empty() {
            return Err(CookieError::Syntax("there is no name and value".into()));
        }
        if has_control(&self.name) || has_control(&self.value) {
            return Err(CookieError::Syntax("it has control characters".into()));
        }
        Ok(self)
    }
}

/// RFC 6265 section 5.2. A wrong attribute is ignored without dropping the cookie; with a repeated
/// attribute the later one wins.
pub(crate) fn parse(text: &str, now_ms: i64) -> Result<SetCookie, CookieError> {
    let (name, value) = name_and_value(text);
    let mut cookie = SetCookie {
        name: name.into(),
        value: value.into(),
        domain: None,
        path: None,
        expires_ms: None,
        max_age: None,
        secure: false,
        http_only: false,
        same_site: None,
        host_only: false,
    }
    .check()?;
    for field in text.split(';').skip(1) {
        let (key, value) = field.split_once('=').unwrap_or((field, ""));
        let value = trim(value);
        match trim(key).to_ascii_lowercase().as_str() {
            "expires" => {
                if let Some(at) = date::parse(value) {
                    cookie.expires_ms = Some(at.saturating_mul(1000));
                }
            }
            "max-age" => cookie.max_age = seconds(value).or(cookie.max_age),
            "domain" => {
                let domain = value.strip_prefix('.').unwrap_or(value);
                if !domain.is_empty() {
                    cookie.domain = Some(domain.into());
                }
            }
            "path" => cookie.path = value.starts_with('/').then(|| value.into()),
            "secure" => cookie.secure = true,
            "httponly" => cookie.http_only = true,
            "samesite" => cookie.same_site = same_site(value),
            _ => {}
        }
    }
    if let Some(seconds) = cookie.max_age {
        cookie.expires_ms = Some(date::after(now_ms, seconds));
    }
    Ok(cookie)
}

pub(crate) fn name_and_value(text: &str) -> (&str, &str) {
    let pair = text.split(';').next().unwrap_or_default();
    let (name, value) = pair.split_once('=').unwrap_or(("", pair));
    (trim(name), trim(value))
}

/// Trims only spaces and tabs: `str::trim` would also swallow the line breaks that have to be reported.
fn trim(text: &str) -> &str {
    text.trim_matches([' ', '\t'])
}

/// A line break in a cookie would inject a stray header into the request.
pub(crate) fn has_control(text: &str) -> bool {
    text.chars().any(|c| c.is_ascii_control())
}

pub(crate) fn same_site(value: &str) -> Option<String> {
    let value = value.to_ascii_lowercase();
    matches!(value.as_str(), "strict" | "lax" | "none").then_some(value)
}

/// Accepts digits only, with an optional leading minus. Numbers too large saturate.
fn seconds(value: &str) -> Option<i64> {
    let (negative, digits) = match value.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, value),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let amount = digits.parse().unwrap_or(i64::MAX);
    Some(if negative { -amount } else { amount })
}
