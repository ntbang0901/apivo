use crate::WireUrl;

/// Nơi giữ cookie mà HTTP client hỏi trước khi gửi và báo lại sau khi nhận.
///
/// Tách thành trait để client không phụ thuộc vào cách lưu cookie.
pub trait CookieStore: Send + Sync {
    /// Giá trị cho header `Cookie`, hoặc `None` khi không có cookie nào khớp.
    fn header_for(&self, url: &WireUrl) -> Option<String>;

    /// Ghi nhận các header `Set-Cookie` của một response. Trả về những cookie bị từ chối.
    fn store(&self, url: &WireUrl, set_cookie: &[String]) -> Vec<RefusedCookie>;
}

/// Cookie mà server gửi nhưng không được nhận. Không giữ giá trị, vì giá trị cookie là bí mật.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefusedCookie {
    /// Rỗng khi server gửi cookie không tên.
    pub name: String,
    pub reason: String,
}
