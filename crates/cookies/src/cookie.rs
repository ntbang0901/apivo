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
    pub secure: bool,
    pub http_only: bool,
    /// `strict`, `lax` hoặc `none`. Giá trị lạ thành `None`.
    pub same_site: Option<String>,
    pub created: i64,
}

impl Cookie {
    pub(crate) fn expired(&self, now: i64) -> bool {
        self.expires.is_some_and(|at| at <= now)
    }

    /// Cùng tên, domain và path thì là một cookie: cái đặt sau ghi đè cái trước.
    pub(crate) fn same_slot(&self, other: &Cookie) -> bool {
        self.name == other.name && self.domain == other.domain && self.path == other.path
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
