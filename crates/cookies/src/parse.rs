use crate::cookie::CookieError;
use crate::date;

/// Nội dung một header `Set-Cookie`, chưa xét tới URL đã gửi nó.
pub(crate) struct SetCookie {
    pub name: String,
    pub value: String,
    /// Không có dấu chấm ở đầu, chưa chuẩn hóa.
    pub domain: Option<String>,
    /// `None` khi không ghi hoặc không bắt đầu bằng `/`.
    pub path: Option<String>,
    pub expires_ms: Option<i64>,
    pub max_age: Option<i64>,
    pub secure: bool,
    pub http_only: bool,
    pub same_site: Option<String>,
    /// Có `domain` cũng chỉ gửi cho đúng host đó. Chỉ có ở cookie chép lại từ kho.
    pub host_only: bool,
}

impl SetCookie {
    pub(crate) fn check(self) -> Result<Self, CookieError> {
        if self.name.is_empty() && self.value.is_empty() {
            return Err(CookieError::Syntax("không có tên và giá trị".into()));
        }
        if has_control(&self.name) || has_control(&self.value) {
            return Err(CookieError::Syntax("có ký tự điều khiển".into()));
        }
        Ok(self)
    }
}

/// RFC 6265 mục 5.2. Thuộc tính sai thì bỏ qua thuộc tính đó, không bỏ cả cookie; thuộc tính
/// lặp lại thì cái sau thắng.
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

/// Chỉ bỏ dấu cách và tab: `str::trim` sẽ nuốt luôn ký tự xuống dòng mà ta cần báo lỗi.
fn trim(text: &str) -> &str {
    text.trim_matches([' ', '\t'])
}

/// Xuống dòng trong cookie sẽ chèn được header lạ vào request.
pub(crate) fn has_control(text: &str) -> bool {
    text.chars().any(|c| c.is_ascii_control())
}

pub(crate) fn same_site(value: &str) -> Option<String> {
    let value = value.to_ascii_lowercase();
    matches!(value.as_str(), "strict" | "lax" | "none").then_some(value)
}

/// Chỉ nhận chữ số, có thể có dấu trừ ở đầu. Số quá lớn được giữ ở mức tối đa.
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
