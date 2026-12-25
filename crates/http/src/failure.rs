use crate::HttpError;

/// Lỗi của một lượt gửi, kèm việc nên làm tiếp.
pub(crate) struct Failure {
    pub error: HttpError,
    pub advice: Advice,
}

impl Failure {
    pub fn give_up(error: HttpError) -> Self {
        let advice = Advice::GiveUp;
        Self { error, advice }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Advice {
    GiveUp,
    /// Kết nối cũ đã chết trước khi request tới nơi, nên gửi lại là an toàn.
    Stale,
    /// Kết nối đứt mà không rõ server đã nhận request chưa. Gửi lại một POST lúc này có thể
    /// thành đặt hàng hai lần.
    Unknown,
    /// Server nói rõ là chưa xử lý request này, gửi lại luôn an toàn.
    NotProcessed,
    /// Server đòi dùng HTTP/1.1 (`HTTP_1_1_REQUIRED`).
    UseHttp1,
}
