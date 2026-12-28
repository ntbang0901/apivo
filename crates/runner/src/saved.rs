use std::{fmt, sync::Arc};

use async_trait::async_trait;
use s1post_script::Clock;

use crate::{event::ItemReport, responses::Answer};

/// Các request đã lưu ngoài collection đang chạy, và response của những lần gửi trước. Dòng lệnh chỉ có
/// một collection nên không cần.
#[async_trait]
pub trait SavedRequests: Send + Sync + fmt::Debug {
    /// Response mới nhất của một request, kể cả request nằm trong collection đang chạy. `request` là ID,
    /// tên, hoặc `tên #đầu-của-ID`.
    async fn latest(&self, request: &str) -> Result<Option<Answer>, String>;

    /// Gửi một request không nằm trong collection đang chạy và chờ kết quả.
    async fn send(&self, request: &str, errand: Errand) -> Result<Arc<ItemReport>, String>;
}

/// Số request chờ nhau nhiều nhất. Mỗi tầng tốn thêm ngăn xếp, và tràn ngăn xếp thì cả app tắt theo.
const MAX_WAITING: usize = 10;

/// Vì sao phải gửi thêm một request.
#[derive(Clone, Debug, Default)]
pub struct Errand {
    /// ID những request đang chờ nó, cái ngoài cùng đứng đầu. Nó mà lại cần một trong số này thì không
    /// request nào xong được.
    pub waiting: Vec<String>,
    /// Để lấy token, không phải để xem response.
    pub for_token: bool,
    /// Khóa của những token mà chuỗi này đang đi đăng nhập để lấy.
    pub(crate) logins: Vec<String>,
    /// Đồng hồ của script đang chờ lần gửi này. Hỏi người dùng thì dừng nó.
    pub clock: Option<Clock>,
}

impl Errand {
    pub(crate) fn with(mut self, waiting: &str) -> Self {
        self.waiting.push(waiting.to_owned());
        self
    }

    /// Lỗi là lý do không được gửi thêm request nào cho chuỗi đang chờ này.
    pub(crate) fn may_grow(&self) -> Result<(), String> {
        if self.waiting.len() < MAX_WAITING {
            return Ok(());
        }
        Err(format!("các request chờ nhau quá {MAX_WAITING} tầng"))
    }
}
