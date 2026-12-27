use s1post_access::Denied;
use s1post_wire::{ErrorBody, ErrorCode, ErrorInfo};
use serde_json::{Value, json};

/// Lỗi trả cho người gọi. `message` là câu tiếng Việt cho người đọc.
#[derive(Clone, Debug)]
pub struct ApiError {
    pub code: ErrorCode,
    pub message: String,
    pub detail: Option<Value>,
    /// Số giây nên chờ trước khi gọi lại.
    pub retry_after: Option<u64>,
}

impl ApiError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            detail: None,
            retry_after: None,
        }
    }

    pub fn body(&self, request_id: &str) -> ErrorBody {
        ErrorBody {
            error: ErrorInfo {
                code: self.code,
                message: self.message.clone(),
                request_id: request_id.into(),
                detail: self.detail.clone(),
            },
        }
    }
}

/// Mọi cách một việc hỏng. `Internal` chỉ vào log, người gọi chỉ biết mã lượt gọi.
#[derive(Debug)]
pub enum Trouble {
    Api(ApiError),
    Internal(String),
}

impl Trouble {
    fn api(code: ErrorCode, message: impl Into<String>) -> Self {
        Self::Api(ApiError::new(code, message))
    }

    fn with(code: ErrorCode, message: impl Into<String>, detail: Value) -> Self {
        let mut error = ApiError::new(code, message);
        error.detail = Some(detail);
        Self::Api(error)
    }

    pub fn unauthorized() -> Self {
        Self::api(
            ErrorCode::Unauthorized,
            "cần đăng nhập: khóa thiếu, sai, hết hạn hoặc đã bị thu",
        )
    }

    /// Không có và không được thấy phải giống nhau, nên chỉ có một câu và không kèm gì.
    pub fn not_found() -> Self {
        Self::api(ErrorCode::NotFound, "không tìm thấy")
    }

    pub fn forbidden(message: &str) -> Self {
        Self::api(ErrorCode::Forbidden, message)
    }

    pub fn forbidden_ask(who: Vec<String>) -> Self {
        Self::with(
            ErrorCode::Forbidden,
            "bạn không được làm việc này",
            json!({ "askTo": who }),
        )
    }

    /// Cần nhập lại `password`, hoặc nhập `code`.
    pub fn confirm(need: &str) -> Self {
        let message = if need == "code" {
            "nhập mã xác thực hai lớp"
        } else {
            "nhập lại mật khẩu để làm tiếp"
        };
        Self::with(ErrorCode::Confirm, message, json!({ "need": need }))
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::api(ErrorCode::Invalid, message)
    }

    pub fn invalid_field(field: &str, message: impl Into<String>) -> Self {
        Self::with(ErrorCode::Invalid, message, json!({ "field": field }))
    }

    pub fn conflict(message: &str) -> Self {
        Self::api(ErrorCode::Conflict, message)
    }

    pub fn forked() -> Self {
        Self::api(
            ErrorCode::Forked,
            "server đã khởi động lại hoặc dữ liệu đã bị thay, cần so lại",
        )
    }

    pub fn resync(view: &str, seq: i64) -> Self {
        Self::with(
            ErrorCode::Resync,
            "cần kéo lại từ đầu",
            json!({ "view": view, "seq": seq }),
        )
    }

    pub fn too_large(message: &str) -> Self {
        Self::api(ErrorCode::TooLarge, message)
    }

    pub fn too_many(seconds: u64) -> Self {
        let mut error = ApiError::new(ErrorCode::TooMany, "gọi quá nhiều, chờ rồi thử lại");
        error.retry_after = Some(seconds.max(1));
        Self::Api(error)
    }

    pub fn busy() -> Self {
        let mut error = ApiError::new(ErrorCode::Busy, "server đang bận, thử lại sau giây lát");
        error.retry_after = Some(1);
        Self::Api(error)
    }
}

impl From<Denied> for Trouble {
    fn from(denied: Denied) -> Self {
        match denied {
            Denied::Unknown => Self::unauthorized(),
            Denied::Hidden => Self::not_found(),
            Denied::Forbidden => Self::forbidden("bạn không được làm việc này"),
            Denied::Broken(error) => Self::Internal(error),
        }
    }
}

macro_rules! internal {
    ($($error:ty),*) => {$(
        impl From<$error> for Trouble {
            fn from(error: $error) -> Self {
                Self::Internal(error.to_string())
            }
        }
    )*};
}

internal!(
    rusqlite::Error,
    std::io::Error,
    serde_json::Error,
    openssl::error::ErrorStack
);

impl std::fmt::Display for Trouble {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Api(error) => f.write_str(&error.message),
            Self::Internal(error) => f.write_str(error),
        }
    }
}

impl std::error::Error for Trouble {}
