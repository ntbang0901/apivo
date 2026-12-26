use std::fmt;

/// Lỗi server trả về theo RFC 6749 mục 5.2, giữ nguyên chữ của server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderError {
    pub code: String,
    pub description: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum OAuthError {
    #[error("chưa điền {0}")]
    Missing(&'static str),
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    Provider(ProviderError),
    #[error("{0}")]
    BadAnswer(String),
    /// Kiểu này phải có người đăng nhập trên trình duyệt.
    #[error("chưa đăng nhập, hoặc phiên đăng nhập đã hết hạn")]
    NeedsLogin,
}

impl fmt::Display for ProviderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "nhà cung cấp trả lỗi {}", self.code)?;
        if let Some(text) = self.description.as_deref() {
            write!(f, ": {}", text.trim().trim_end_matches('.'))?;
        }
        match self.meaning() {
            Some(meaning) => write!(f, ". {meaning}"),
            None => Ok(()),
        }
    }
}

impl ProviderError {
    /// Mã chuẩn nghĩa là gì và nên xem lại chỗ nào.
    pub fn meaning(&self) -> Option<&'static str> {
        Some(match self.code.as_str() {
            "invalid_client" => {
                "Client ID hoặc client secret sai, hoặc nhà cung cấp muốn nhận chúng ở chỗ khác: \
                 thử đổi \"Gửi thông tin client\" giữa header và body"
            }
            "invalid_grant" => {
                "Mã đăng nhập, mật khẩu hoặc refresh token sai, đã dùng hoặc đã hết hạn. \
                 Hãy lấy token lại từ đầu"
            }
            "invalid_request" => {
                "Request thiếu hoặc thừa tham số. Xem lại scope, địa chỉ callback và tham số thêm"
            }
            "unauthorized_client" => {
                "Client này chưa được phép dùng cách lấy token đang chọn. Bật nó ở trang quản lý \
                 của nhà cung cấp"
            }
            "unsupported_grant_type" => "Nhà cung cấp không hỗ trợ cách lấy token đang chọn",
            "unsupported_response_type" => {
                "Nhà cung cấp không hỗ trợ kiểu trả lời này. Với Implicit, hãy đổi sang \
                 Authorization Code kèm PKCE"
            }
            "invalid_scope" => "Scope sai hoặc client này không được cấp scope đó",
            "invalid_target" => "Resource hoặc audience không đúng với nhà cung cấp",
            "access_denied" => "Người dùng hoặc nhà cung cấp đã từ chối cấp quyền",
            "redirect_uri_mismatch" => {
                "Địa chỉ callback chưa được khai báo ở trang quản lý của nhà cung cấp"
            }
            "login_required" | "interaction_required" | "consent_required" => {
                "Cần đăng nhập lại trên trình duyệt"
            }
            "expired_token" => "Mã đăng nhập đã hết hạn. Hãy lấy mã mới",
            "server_error" => "Lỗi bên nhà cung cấp",
            "temporarily_unavailable" => "Nhà cung cấp đang quá tải. Thử lại sau ít phút",
            _ => return None,
        })
    }
}
