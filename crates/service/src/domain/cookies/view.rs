use s1post_cookies::{Cookie, Jar};
use s1post_core::WireUrl;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use url::Host;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) struct CookieDraft {
    pub name: String,
    pub value: String,
    /// Không có dấu chấm ở đầu.
    pub domain: String,
    /// Chỉ gửi cho đúng tên miền này, không gửi cho tên miền con.
    pub host_only: bool,
    pub path: String,
    /// Mili giây từ 1970. `null` là cookie của phiên.
    pub expires: Option<i64>,
    pub secure: bool,
    pub http_only: bool,
    /// `strict`, `lax` hoặc `none`.
    pub same_site: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub(super) struct CookieView {
    #[serde(flatten)]
    pub cookie: CookieDraft,
    pub created: i64,
}

impl From<Cookie> for CookieView {
    fn from(cookie: Cookie) -> Self {
        Self {
            created: cookie.created.saturating_mul(1000),
            cookie: CookieDraft {
                name: cookie.name,
                value: cookie.value,
                domain: cookie.domain,
                host_only: cookie.host_only,
                path: cookie.path,
                expires: cookie.expires.map(|at| at.saturating_mul(1000)),
                secure: cookie.secure,
                http_only: cookie.http_only,
                same_site: cookie.same_site,
            },
        }
    }
}

impl CookieView {
    /// `now` tính bằng giây.
    pub fn is_expired(&self, now: i64) -> bool {
        self.cookie.expires.is_some_and(|at| at / 1000 <= now)
    }
}

/// Ô mà lỗi nằm trong đó.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(super) enum CookieField {
    Name,
    Value,
    Domain,
    Path,
    Expires,
    /// Ô dán cả đoạn.
    Text,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub(super) struct CookieProblem {
    pub field: CookieField,
    pub message: String,
}

impl CookieProblem {
    pub fn new(field: CookieField, message: impl Into<String>) -> Self {
        Self {
            field,
            message: message.into(),
        }
    }
}

impl CookieDraft {
    /// Bản đã bỏ khoảng trắng thừa, đưa tên miền về dạng kho cookie dùng, hoặc chỗ sai đầu tiên.
    pub fn checked(self, nameless: bool) -> Result<Self, CookieProblem> {
        let wrong = |field, message: &str| Err(CookieProblem::new(field, message));
        let trim = |text: &str| text.trim_matches([' ', '\t']).to_owned();
        let cookie = Self {
            name: trim(&self.name),
            value: trim(&self.value),
            path: match trim(&self.path) {
                path if path.is_empty() => "/".into(),
                path => path,
            },
            domain: domain(&self.domain)?,
            ..self
        };
        if cookie.name.is_empty() && !nameless {
            return wrong(CookieField::Name, "cookie phải có tên");
        }
        if cookie.name.contains(['=', ';']) || has_control(&cookie.name) {
            return wrong(
                CookieField::Name,
                "tên không được chứa dấu =, dấu ; và ký tự điều khiển",
            );
        }
        if cookie.value.contains(';') || has_control(&cookie.value) {
            return wrong(
                CookieField::Value,
                "giá trị không được chứa dấu ; và ký tự điều khiển",
            );
        }
        if !cookie.path.starts_with('/') || cookie.path.contains(';') || has_control(&cookie.path) {
            return wrong(
                CookieField::Path,
                "đường dẫn phải bắt đầu bằng / và không chứa dấu ;",
            );
        }
        Ok(cookie)
    }

    /// Ghi vào kho như thể server vừa đặt nó lúc `now` (giây từ 1970).
    pub fn put_in(&self, jar: &Jar, now: i64) -> Result<(), CookieProblem> {
        let age = self
            .expires
            .map(|at| at.div_euclid(1000).saturating_sub(now));
        if age.is_some_and(|age| age <= 0) {
            return Err(CookieProblem::new(
                CookieField::Expires,
                "thời điểm này đã qua, cookie sẽ không bao giờ được gửi",
            ));
        }
        jar.set_at(&self.url(), &self.set_cookie(age), now)
            .map(|_| ())
            .map_err(|error| CookieProblem::new(CookieField::Name, error.to_string()))
    }

    pub fn take_from(&self, jar: &Jar) {
        // Mốc 0 để kho không nhân tiện dọn luôn các cookie hết hạn khác đang hiện trên màn hình.
        let _ = jar.set_at(&self.url(), &self.set_cookie(Some(0)), 0);
    }

    /// Địa chỉ đại diện, đủ để kho cookie biết ai đang đặt.
    pub fn url(&self) -> WireUrl {
        WireUrl {
            scheme: "https".into(),
            username: None,
            password: None,
            host: self.domain.clone(),
            port: None,
            path: "/".into(),
            query: None,
            fragment: None,
        }
    }

    /// Nội dung header `Set-Cookie` tạo ra đúng cookie này.
    fn set_cookie(&self, age: Option<i64>) -> String {
        let mut text = format!("{}={}; Path={}", self.name, self.value, self.path);
        if !self.host_only {
            text += &format!("; Domain={}", self.domain);
        }
        if let Some(age) = age {
            text += &format!("; Max-Age={age}");
        }
        if self.secure {
            text += "; Secure";
        }
        if self.http_only {
            text += "; HttpOnly";
        }
        if let Some(same_site) = &self.same_site {
            text += &format!("; SameSite={same_site}");
        }
        text
    }
}

fn has_control(text: &str) -> bool {
    text.chars().any(|c| c.is_ascii_control())
}

pub(super) fn domain(text: &str) -> Result<String, CookieProblem> {
    let text = text.trim();
    let text = text.strip_prefix('.').unwrap_or(text);
    let wrong = |message: &str| Err(CookieProblem::new(CookieField::Domain, message));
    if text.is_empty() {
        return wrong("cần tên miền, ví dụ api.example.com");
    }
    if text.contains('/') {
        return wrong("chỉ ghi tên miền, không kèm https:// và đường dẫn");
    }
    match Host::parse(text) {
        Ok(Host::Domain(name)) => Ok(name),
        Ok(Host::Ipv4(ip)) => Ok(ip.to_string()),
        Ok(Host::Ipv6(ip)) => Ok(ip.to_string()),
        Err(_) if text.contains(':') => {
            wrong("cookie dùng chung cho mọi cổng, nên chỉ ghi tên miền, không kèm cổng")
        }
        Err(_) => wrong("tên miền này không hợp lệ"),
    }
}
