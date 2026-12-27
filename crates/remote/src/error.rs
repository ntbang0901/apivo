use s1post_core::APP_NAME;
use s1post_http::HttpError;
use s1post_wire::ErrorInfo;

/// Không câu nào chứa khóa đăng nhập.
#[derive(Debug, thiserror::Error)]
pub enum RemoteError {
    #[error("không nối được tới server: {0}")]
    Offline(String),
    #[error(
        "server ở địa chỉ này không phải server bạn đã nối. Có thể chủ server vừa đổi chứng chỉ, \
         cũng có thể có người đứng giữa. Hỏi chủ server rồi dán link mời mới"
    )]
    WrongServer {
        /// Vân tay của chứng chỉ server vừa trình.
        seen: Option<[u8; 32]>,
    },
    #[error("{0}")]
    NoKey(String),
    #[error("{}", .0.message)]
    Refused(Box<ErrorInfo>),
    #[error("{}", version(*server))]
    Version { server: u32 },
    #[error(
        "server trả về thứ app không đọc được. Kiểm tra địa chỉ có đúng là server {APP_NAME} không"
    )]
    Broken,
}

fn version(server: u32) -> &'static str {
    if server > 1 {
        "server này mới hơn app. Hãy cập nhật app"
    } else {
        "server này cũ hơn app. Nhờ chủ server cập nhật"
    }
}

impl From<HttpError> for RemoteError {
    fn from(error: HttpError) -> Self {
        match error {
            HttpError::WrongServer { seen } => Self::WrongServer { seen },
            other => Self::Offline(other.to_string()),
        }
    }
}
