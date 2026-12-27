use std::borrow::Cow;
use std::fmt;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use s1post_core::{CookieStore, RefusedCookie, WireUrl};
use serde_json::Value;

use crate::accept::accept;
use crate::cookie::{Cookie, CookieError, Entry};
use crate::parse::SetCookie;
use crate::writer::Writer;
use crate::{date, domain, file, parse};

/// Kho cookie dùng chung giữa nhiều luồng.
///
/// Các hàm `*_at` nhận thời điểm hiện tại (giây từ 1970) thay vì đọc đồng hồ.
#[derive(Default)]
pub struct Jar {
    /// Xếp theo lúc tạo. Ghi đè giữ nguyên chỗ cũ, nên không cần so `created` khi hai cookie
    /// được tạo trong cùng một giây.
    pub(crate) entries: Mutex<Vec<Entry>>,
}

impl Jar {
    pub fn new() -> Self {
        Self::default()
    }

    /// Đọc JSON do `tough-cookie` xuất ra (`newman --export-cookie-jar`).
    pub fn from_json(text: &str) -> Result<Self, CookieError> {
        Ok(Self {
            entries: Mutex::new(file::read(text, clock())?),
        })
    }

    pub fn to_json(&self) -> Value {
        let now = clock();
        let entries = self.lock();
        file::write(entries.iter().filter(|e| !e.expired(now)))
    }

    /// Cookie sẽ được gửi tới URL này, theo thứ tự của RFC 6265 mục 5.4.
    pub fn matching(&self, url: &WireUrl) -> Vec<Cookie> {
        self.receivable(url, clock())
    }

    pub fn matching_at(&self, url: &WireUrl, now: i64) -> Vec<Cookie> {
        self.receivable(url, millis(now))
    }

    fn receivable(&self, url: &WireUrl, now: i64) -> Vec<Cookie> {
        let target = Target::new(url);
        let mut found: Vec<Cookie> = self
            .lock()
            .iter()
            .filter(|e| !e.expired(now) && target.receives(e.cookie()))
            .map(|e| e.cookie().clone())
            .collect();
        found.sort_by_key(|c| std::cmp::Reverse(c.path.len()));
        found
    }

    /// Giá trị header `Cookie` cho URL này.
    pub fn header_for_at(&self, url: &WireUrl, now: i64) -> Option<String> {
        header(self.matching_at(url, now))
    }

    /// Ghi một cookie theo cú pháp của header `Set-Cookie`.
    ///
    /// Cookie đã hết hạn là lệnh xóa: cookie cũ bị bỏ, và cookie trả về không nằm trong kho.
    pub fn set(&self, url: &WireUrl, set_cookie: &str) -> Result<Cookie, CookieError> {
        let now = clock();
        self.put_one(url, parse::parse(set_cookie, now)?, now)
    }

    pub fn set_at(&self, url: &WireUrl, set_cookie: &str, now: i64) -> Result<Cookie, CookieError> {
        let now = millis(now);
        self.put_one(url, parse::parse(set_cookie, now)?, now)
    }

    /// Ghi một cookie đã tách sẵn từng phần: dấu `;` hay `=` trong giá trị không thành thuộc tính.
    ///
    /// `domain` và `path` rỗng thì lấy theo URL. `max_age` thắng `expires`; `created` bị bỏ qua.
    pub fn put(&self, url: &WireUrl, cookie: Cookie) -> Result<Cookie, CookieError> {
        let now = clock();
        let domain = cookie.domain.strip_prefix('.').unwrap_or(&cookie.domain);
        let parsed = SetCookie {
            domain: (!domain.is_empty()).then(|| domain.to_owned()),
            path: Some(cookie.path).filter(|path| path.starts_with('/')),
            expires_ms: match cookie.max_age {
                Some(age) => Some(date::after(now, age)),
                None => cookie.expires.map(millis),
            },
            max_age: cookie.max_age,
            secure: cookie.secure,
            http_only: cookie.http_only,
            same_site: cookie.same_site.as_deref().and_then(parse::same_site),
            host_only: cookie.host_only,
            name: cookie.name,
            value: cookie.value,
        };
        self.put_one(url, parsed.check()?, now)
    }

    fn put_one(&self, url: &WireUrl, parsed: SetCookie, now: i64) -> Result<Cookie, CookieError> {
        let entry = accept(url, parsed, now)?;
        let mut entries = self.lock();
        let mut writer = Writer::new(&mut entries, now);
        Ok(writer.put(entry))
    }

    /// Xóa cookie trùng tên mà URL này nhận được. Trả về có xóa được gì không.
    ///
    /// Giống Postman: cookie `Secure` hoặc cookie ở path sâu hơn không bị xóa bởi một URL không
    /// nhận được chúng.
    pub fn remove(&self, url: &WireUrl, name: &str) -> bool {
        let (target, now) = (Target::new(url), clock());
        let mut entries = self.lock();
        entries.retain(|e| !e.expired(now));
        let before = entries.len();
        entries.retain(|e| e.cookie().name != name || !target.receives(e.cookie()));
        entries.len() < before
    }

    /// Xóa cookie của một URL, hoặc tất cả khi không truyền URL.
    pub fn clear(&self, url: Option<&WireUrl>) {
        let mut entries = self.lock();
        match url.map(Target::new) {
            Some(target) => entries.retain(|e| !target.receives(e.cookie())),
            None => entries.clear(),
        }
    }

    /// Mọi cookie còn hạn.
    pub fn all(&self) -> Vec<Cookie> {
        self.alive(clock())
    }

    pub fn all_at(&self, now: i64) -> Vec<Cookie> {
        self.alive(millis(now))
    }

    fn alive(&self, now: i64) -> Vec<Cookie> {
        self.lock()
            .iter()
            .filter(|e| !e.expired(now))
            .map(|e| e.cookie().clone())
            .collect()
    }

    /// Không có thao tác nào để danh sách dở dang giữa chừng, nên một luồng khác từng panic
    /// không làm kho hỏng.
    pub(crate) fn lock(&self) -> MutexGuard<'_, Vec<Entry>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl CookieStore for Jar {
    fn header_for(&self, url: &WireUrl) -> Option<String> {
        header(self.matching(url))
    }

    fn store(&self, url: &WireUrl, set_cookie: &[String]) -> Vec<RefusedCookie> {
        let now = clock();
        let mut entries = self.lock();
        let mut writer = Writer::new(&mut entries, now);
        let mut refused = Vec::new();
        // Một cookie hỏng không được làm mất các cookie còn lại.
        for text in set_cookie {
            match parse::parse(text, now).and_then(|parsed| accept(url, parsed, now)) {
                Ok(entry) => {
                    writer.put(entry);
                }
                Err(error) => refused.push(RefusedCookie {
                    name: parse::name_and_value(text).0.to_owned(),
                    reason: error.into_reason(),
                }),
            }
        }
        refused
    }
}

/// Giá trị cookie là bí mật, nên chỉ in số lượng.
impl fmt::Debug for Jar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Jar")
            .field("cookies", &self.lock().len())
            .finish()
    }
}

struct Target<'a> {
    host: String,
    path: Cow<'a, str>,
    secure: bool,
}

impl<'a> Target<'a> {
    fn new(url: &'a WireUrl) -> Self {
        let host = url.host.to_ascii_lowercase();
        Self {
            secure: domain::is_secure(url, &host),
            path: match url.path.as_str() {
                "" => "/".into(),
                path => domain::encoded_path(path),
            },
            host,
        }
    }

    fn receives(&self, cookie: &Cookie) -> bool {
        let same_place = if cookie.host_only {
            self.host == cookie.domain
        } else {
            domain::domain_match(&self.host, &cookie.domain)
        };
        same_place
            && domain::path_match(&self.path, &domain::encoded_path(&cookie.path))
            && (self.secure || !cookie.secure)
    }
}

fn header(cookies: Vec<Cookie>) -> Option<String> {
    let pairs: Vec<String> = cookies
        .into_iter()
        .map(|c| match c.name.as_str() {
            "" => c.value,
            name => format!("{name}={}", c.value),
        })
        .collect();
    (!pairs.is_empty()).then(|| pairs.join("; "))
}

fn millis(seconds: i64) -> i64 {
    seconds.saturating_mul(1000)
}

/// Mili giây từ 1970.
pub(crate) fn clock() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |passed| passed.as_millis() as i64)
}
