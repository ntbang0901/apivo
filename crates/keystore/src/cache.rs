//! Một tài liệu lấy được từ kho, và lúc nào thì nó quá cũ.

use std::time::{Duration, Instant};

use serde_json::Value;

use crate::now;

/// Secret động sinh tài khoản mới mỗi lần đọc, nên tên và mật khẩu của một request phải lấy từ cùng một
/// tài liệu, kể cả khi người dùng đặt không giữ.
const PAIRED: Duration = Duration::from_secs(5);

/// Một tài liệu lấy được từ kho.
pub(crate) struct Fetched {
    pub value: Value,
    /// Kho chỉ cho giữ chừng này.
    pub lease: Option<Duration>,
    /// Mỗi lần đọc sinh ra một bộ khác.
    pub dynamic: bool,
    /// Đổi liên tục, không được giữ.
    pub volatile: bool,
}

impl Fetched {
    pub fn plain(value: Value) -> Self {
        Self {
            value,
            lease: None,
            dynamic: false,
            volatile: false,
        }
    }
}

pub(crate) struct Held {
    pub value: Value,
    at: Instant,
    /// Đồng hồ máy còn chạy khi máy ngủ, `Instant` thì không.
    wall: i64,
    lease: Option<Duration>,
    dynamic: bool,
}

impl Held {
    pub fn of(fetched: &Fetched) -> Self {
        Self {
            value: fetched.value.clone(),
            at: Instant::now(),
            wall: now(),
            lease: fetched.lease,
            dynamic: fetched.dynamic,
        }
    }

    pub fn age(&self) -> Duration {
        let wall = u64::try_from(now() - self.wall).unwrap_or_default();
        self.at.elapsed().max(Duration::from_millis(wall))
    }

    pub fn is_fresh(&self, max_age: Duration) -> bool {
        let mut limit = match self.dynamic {
            true => max_age.max(PAIRED),
            false => max_age,
        };
        if let Some(lease) = self.lease {
            limit = limit.min(lease.mul_f64(0.9));
        }
        self.age() < limit
    }
}
