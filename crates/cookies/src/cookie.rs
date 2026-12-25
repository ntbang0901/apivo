use serde::{Deserialize, Serialize};

/// Thời điểm tính bằng giây từ 1970.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cookie {
    /// Rỗng khi server gửi `Set-Cookie: abc` không có dấu `=`; khi đó chỉ `value` được gửi lại.
    pub name: String,
    pub value: String,
    /// Không có dấu chấm ở đầu.
    pub domain: String,
    /// Chỉ gửi cho đúng domain, không gửi cho tên miền con.
    pub host_only: bool,
    pub path: String,
    /// `None` là cookie của phiên.
    pub expires: Option<i64>,
    /// `Max-Age` như lúc đặt. Hạn thật nằm ở `expires`.
    pub max_age: Option<i64>,
    pub secure: bool,
    pub http_only: bool,
    /// `strict`, `lax` hoặc `none`. Giá trị lạ thành `None`.
    pub same_site: Option<String>,
    pub created: i64,
}

/// Tên, domain và path. Trùng cả ba thì là một cookie: cái đặt sau ghi đè cái trước.
pub(crate) type Slot = (String, String, String);

/// Cookie nằm trong kho. Các mốc ở đây tính bằng mili giây: làm tròn thì cookie có tuổi ngắn mất
/// sớm tới một giây, và file ghi lại không giống file đã đọc.
#[derive(Clone)]
pub(crate) struct Entry {
    cookie: Cookie,
    created_ms: i64,
    expires_ms: Option<i64>,
}

impl Entry {
    /// Mốc theo giây trong `cookie` được tính lại từ hai mốc mili giây.
    pub(crate) fn new(cookie: Cookie, created_ms: i64, expires_ms: Option<i64>) -> Self {
        let mut entry = Self {
            cookie,
            created_ms,
            expires_ms,
        };
        entry.cookie.expires = expires_ms.map(|at| at.div_euclid(1000));
        entry.created_at(created_ms);
        entry
    }

    pub(crate) fn created_at(&mut self, ms: i64) {
        self.created_ms = ms;
        self.cookie.created = ms.div_euclid(1000);
    }

    pub(crate) fn cookie(&self) -> &Cookie {
        &self.cookie
    }

    pub(crate) fn created_ms(&self) -> i64 {
        self.created_ms
    }

    pub(crate) fn expires_ms(&self) -> Option<i64> {
        self.expires_ms
    }

    pub(crate) fn expired(&self, now_ms: i64) -> bool {
        self.expires_ms.is_some_and(|at| at <= now_ms)
    }

    pub(crate) fn slot(&self) -> Slot {
        let Cookie {
            name, domain, path, ..
        } = &self.cookie;
        (name.clone(), domain.clone(), path.clone())
    }
}

/// Thông báo không bao giờ chứa giá trị cookie, vì lỗi có thể đi vào log.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum CookieError {
    #[error("cookie không đọc được: {0}")]
    Syntax(String),
    #[error("cookie bị từ chối: {0}")]
    Rejected(String),
    #[error("file cookie không đúng dạng: {0}")]
    File(String),
}

impl CookieError {
    /// Chỉ phần lý do, để ghép vào một câu khác.
    pub(crate) fn into_reason(self) -> String {
        match self {
            Self::Syntax(reason) | Self::Rejected(reason) | Self::File(reason) => reason,
        }
    }
}
